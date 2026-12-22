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
    Picker(ControlId),
    Value(ControlId),
    ValueIcon(ControlId),
    Source(ControlId, i32),
    Picks(ControlId),
    Palette(ControlId, i32),
    Embed(ControlId),
    Floor(ControlId),
    Sample(ControlId, i32),
    Pack(ControlId, i32),
    Tool(ControlId, i32),
    Rule(ControlId, i32),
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
            Self::Picker(c) => format!("{PREFIX}{}_picker", c.0),
            Self::Value(c) => format!("{PREFIX}{}_value", c.0),
            Self::ValueIcon(c) => format!("{PREFIX}{}_varicon", c.0),
            Self::Source(c, v) => format!("{PREFIX}{}_source_{v}", c.0),
            Self::Picks(c) => format!("{PREFIX}{}_picks", c.0),
            Self::Palette(c, v) => format!("{PREFIX}{}_palette_{v}", c.0),
            Self::Embed(c) => format!("{PREFIX}{}_embed", c.0),
            Self::Floor(c) => format!("{PREFIX}{}_floor", c.0),
            Self::Sample(c, v) => format!("{PREFIX}{}_sample_{v}", c.0),
            Self::Pack(c, v) => format!("{PREFIX}{}_pack_{v}", c.0),
            Self::Tool(c, v) => format!("{PREFIX}{}_tool_{v}", c.0),
            Self::Rule(c, v) => format!("{PREFIX}{}_rule_{v}", c.0),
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
            ("picker", None) => Self::Picker(control),
            ("value", None) => Self::Value(control),
            ("varicon", None) => Self::ValueIcon(control),
            ("source", Some(v)) => Self::Source(control, v),
            ("palette", Some(v)) => Self::Palette(control, v),
            ("picks", None) => Self::Picks(control),
            ("embed", None) => Self::Embed(control),
            ("floor", None) => Self::Floor(control),
            ("sample", Some(v)) => Self::Sample(control, v),
            ("pack", Some(v)) => Self::Pack(control, v),
            ("tool", Some(v)) => Self::Tool(control, v),
            ("rule", Some(v)) => Self::Rule(control, v),
            _ => return None,
        })
    }

    pub fn control(self) -> Option<ControlId> {
        match self {
            Self::Close | Self::Menu | Self::Save | Self::Cancel | Self::Snapshot => None,
            Self::Radio(c, _)
            | Self::Check(c, _)
            | Self::Source(c, _)
            | Self::Palette(c, _)
            | Self::Sample(c, _)
            | Self::Pack(c, _)
            | Self::Tool(c, _)
            | Self::Rule(c, _) => Some(c),
            Self::Input(c)
            | Self::Number(c)
            | Self::Left(c)
            | Self::Right(c)
            | Self::Knob(c)
            | Self::Mode(c)
            | Self::Dropdown(c)
            | Self::Button(c)
            | Self::Expand(c)
            | Self::Picker(c)
            | Self::Value(c)
            | Self::ValueIcon(c)
            | Self::Embed(c)
            | Self::Picks(c)
            | Self::Floor(c) => Some(c),
        }
    }

    pub fn target_bitmap(control: ControlId) -> String {
        format!("{PREFIX}{}_target", control.0)
    }

    pub fn pack_icon(control: ControlId, pack: i32) -> String {
        format!("{PREFIX}{}_packicon_{pack}", control.0)
    }

    pub fn message_bubble(control: ControlId) -> String {
        format!("{PREFIX}{}_bubble", control.0)
    }

    pub fn item_icon(control: ControlId, index: usize) -> String {
        format!("{PREFIX}{}_itemicon_{index}", control.0)
    }

    pub fn sample_note(control: ControlId, index: i32) -> String {
        format!("{PREFIX}{}_note_{index}", control.0)
    }

    pub fn anchor(control: ControlId) -> String {
        format!("{PREFIX}{}_anchor", control.0)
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
            Hit::Picker(c),
            Hit::Value(c),
            Hit::ValueIcon(c),
            Hit::Floor(c),
            Hit::Source(c, -20),
            Hit::Palette(c, 4),
            Hit::Sample(c, 9),
            Hit::Pack(c, 80),
            Hit::Tool(c, 13),
            Hit::Rule(c, 4),
        ] {
            assert_eq!(Hit::parse(&hit.name()), Some(hit));
        }
        assert_eq!(Hit::from_path(&["frame".into(), "wired_3_left".into(), "icon".into()]), Some(Hit::Left(c)));
    }
}
