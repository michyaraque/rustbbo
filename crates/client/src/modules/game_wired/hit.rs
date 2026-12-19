use super::form::ControlId;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Hit {
    Close,
    Menu,
    Save,
    Cancel,
    Snapshot,
    Radio(ControlId, i32),
    Check(ControlId, i32),
    Input(ControlId),
    Number(ControlId),
    Left(ControlId),
    Right(ControlId),
    Knob(ControlId),
    Mode(ControlId),
    Dropdown(ControlId),
    Button(ControlId),
    Expand(ControlId),
}

const PREFIX: &str = "wired_";
const CLOSE: &str = "header_button_close";
const MENU: &str = "header_button_menu";

impl Hit {
    pub fn name(self) -> String {
        match self {
            Self::Close => CLOSE.into(),
            Self::Menu => MENU.into(),
            Self::Save => format!("{PREFIX}save"),
            Self::Cancel => format!("{PREFIX}cancel"),
            Self::Snapshot => format!("{PREFIX}snapshot"),
            Self::Radio(c, v) => format!("{PREFIX}{}_radio_{v}", c.0),
            Self::Check(c, v) => format!("{PREFIX}{}_check_{v}", c.0),
            Self::Input(c) => format!("{PREFIX}{}_input", c.0),
            Self::Number(c) => format!("{PREFIX}{}_number", c.0),
            Self::Left(c) => format!("{PREFIX}{}_left", c.0),
            Self::Right(c) => format!("{PREFIX}{}_right", c.0),
            Self::Knob(c) => format!("{PREFIX}{}_knob", c.0),
            Self::Mode(c) => format!("{PREFIX}{}_mode", c.0),
            Self::Dropdown(c) => format!("{PREFIX}{}_dropdown", c.0),
            Self::Button(c) => format!("{PREFIX}{}_button", c.0),
            Self::Expand(c) => format!("{PREFIX}{}_expand", c.0),
        }
    }

    pub fn parse(name: &str) -> Option<Self> {
        match name {
            CLOSE => return Some(Self::Close),
            MENU => return Some(Self::Menu),
            _ => {}
        }
        let rest = name.strip_prefix(PREFIX)?;
        match rest {
            "save" => return Some(Self::Save),
            "cancel" => return Some(Self::Cancel),
            "snapshot" => return Some(Self::Snapshot),
            _ => {}
        }
        let mut parts = rest.split('_');
        let control = ControlId(parts.next()?.parse().ok()?);
        let part = parts.next()?;
        let value = parts.next().and_then(|v| v.parse::<i32>().ok());
        Some(match (part, value) {
            ("radio", Some(v)) => Self::Radio(control, v),
            ("check", Some(v)) => Self::Check(control, v),
            ("input", None) => Self::Input(control),
            ("number", None) => Self::Number(control),
            ("left", None) => Self::Left(control),
            ("right", None) => Self::Right(control),
            ("knob", None) => Self::Knob(control),
            ("mode", None) => Self::Mode(control),
            ("dropdown", None) => Self::Dropdown(control),
            ("button", None) => Self::Button(control),
            ("expand", None) => Self::Expand(control),
            _ => return None,
        })
    }

    pub fn from_path(path: &[String]) -> Option<Self> {
        path.iter().rev().find_map(|p| Self::parse(p))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hit_names_round_trip() {
        let c = ControlId(3);
        for hit in [
            Hit::Close,
            Hit::Menu,
            Hit::Save,
            Hit::Cancel,
            Hit::Snapshot,
            Hit::Radio(c, -1),
            Hit::Check(c, 2),
            Hit::Input(c),
            Hit::Number(c),
            Hit::Left(c),
            Hit::Right(c),
            Hit::Knob(c),
            Hit::Mode(c),
            Hit::Dropdown(c),
            Hit::Button(c),
            Hit::Expand(c),
        ] {
            assert_eq!(Hit::parse(&hit.name()), Some(hit));
        }
        assert_eq!(Hit::from_path(&["frame".into(), "wired_3_left".into(), "icon".into()]), Some(Hit::Left(c)));
    }
}
