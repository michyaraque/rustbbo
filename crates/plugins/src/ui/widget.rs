use std::borrow::Cow;
use std::cell::Cell;

use serde::de::Error;
use serde::{Deserialize, Deserializer, Serialize};

use super::Direction;
use crate::color::Color;

/// A picture of a plugin.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Image(Cow<'static, str>);

impl Image {
    #[doc(hidden)]
    pub const fn own(file: &'static str) -> Self {
        Self(Cow::Borrowed(file))
    }

    /// The name of its file, inside `images`.
    pub fn file(&self) -> &str {
        &self.0
    }
}

/// Something a view shows. The number names it when the user touches it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Widget {
    pub id: u32,
    pub tip: String,
    pub is_enabled: bool,
    /// Whether it is in the middle of its line. Only for texts and pictures.
    pub is_centred: bool,
    /// Whether it is clicked as one thing, with all that is inside. Only for rows and columns.
    pub is_whole: bool,
    pub kind: Kind,
}

/// How a text is written.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct TextLook {
    pub color: Option<Color>,
    pub is_bold: bool,
    pub is_small: bool,
}

/// What a tab shows in the strip or in the column of its window.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TabHead {
    pub title: String,
    pub icon: Option<Image>,
    pub tip: String,
}

const DEEPEST: u32 = 24;

thread_local! {
    static DEPTH: Cell<u32> = const { Cell::new(0) };
}

/// Reads the widgets that are inside another one. A message with too many levels is refused instead of filling the stack.
fn shallow<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Vec<Widget>, D::Error> {
    let depth = DEPTH.get();
    if depth >= DEEPEST {
        return Err(D::Error::custom("too many widgets one inside another"));
    }
    DEPTH.set(depth + 1);
    let widgets = Vec::deserialize(deserializer);
    DEPTH.set(depth);
    widgets
}

/// What a widget is.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum Kind {
    Text {
        text: String,
        look: TextLook,
    },
    Title(String),
    Separator,
    Space(u32),
    Button {
        label: String,
        question: String,
    },
    Link(String),
    Toggle {
        label: String,
        is_on: bool,
    },
    Input {
        label: String,
        value: String,
        placeholder: String,
        longest: u32,
        lines: u32,
        is_secret: bool,
    },
    Slider {
        label: String,
        value: f64,
        least: f64,
        most: f64,
        step: f64,
    },
    Choice {
        label: String,
        options: Vec<String>,
        chosen: Option<u32>,
    },
    Radio {
        label: String,
        options: Vec<String>,
        chosen: Option<u32>,
    },
    Color {
        label: String,
        value: Color,
    },
    Progress {
        label: String,
        part: f32,
    },
    Image(Image),
    Avatar {
        figure: String,
        facing: Direction,
        is_head: bool,
    },
    Furni {
        name: String,
    },
    Badge {
        code: String,
    },
    Row(#[serde(deserialize_with = "shallow")] Vec<Widget>),
    Column(#[serde(deserialize_with = "shallow")] Vec<Widget>),
    Grid {
        columns: u32,
        #[serde(deserialize_with = "shallow")]
        cells: Vec<Widget>,
    },
    List {
        height: u32,
        #[serde(deserialize_with = "shallow")]
        rows: Vec<Widget>,
    },
    Group {
        title: String,
        #[serde(deserialize_with = "shallow")]
        inside: Vec<Widget>,
    },
    Tabs {
        heads: Vec<TabHead>,
        chosen: u32,
        #[serde(deserialize_with = "shallow")]
        body: Vec<Widget>,
    },
    View {
        file: Cow<'static, str>,
        parts: Vec<Part>,
    },
}

impl Widget {
    /// One that can be used, without a tip.
    pub fn new(id: u32, kind: Kind) -> Self {
        Self { id, tip: String::new(), is_enabled: true, is_centred: false, is_whole: false, kind }
    }
}

impl Kind {
    /// The widgets it has inside.
    pub fn inside(&self) -> &[Widget] {
        match self {
            Self::Row(inside)
            | Self::Column(inside)
            | Self::Grid { cells: inside, .. }
            | Self::List { rows: inside, .. }
            | Self::Group { inside, .. }
            | Self::Tabs { body: inside, .. } => inside,
            _ => &[],
        }
    }

    /// The widgets it has inside, to change them.
    pub fn inside_mut(&mut self) -> Option<&mut Vec<Widget>> {
        match self {
            Self::Row(inside)
            | Self::Column(inside)
            | Self::Grid { cells: inside, .. }
            | Self::List { rows: inside, .. }
            | Self::Group { inside, .. }
            | Self::Tabs { body: inside, .. } => Some(inside),
            _ => None,
        }
    }
}

/// An element of a view written in HTML and what the plugin says about it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Part {
    pub id: u32,
    pub name: Cow<'static, str>,
    pub is_shown: bool,
    pub is_enabled: bool,
    pub value: PartValue,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub enum PartValue {
    #[default]
    AsWritten,
    Text(String),
    Field(String),
    IsOn(bool),
    Picked {
        options: Vec<String>,
        chosen: Option<u32>,
    },
    Image(Image),
}

/// What the user did with a widget.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Touch {
    pub id: u32,
    pub change: Change,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum Change {
    Clicked,
    Text(String),
    Number(f64),
    Picked(u32),
    Color(Color),
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::wire;

    fn nested(levels: u32) -> Widget {
        (0..levels).fold(Widget::new(0, Kind::Separator), |inside, id| Widget::new(id, Kind::Row(vec![inside])))
    }

    #[test]
    fn widgets_too_deep_are_refused() {
        let read = |levels| wire::decode::<Widget>(&wire::encode(&nested(levels)));
        assert_eq!(read(DEEPEST), Some(nested(DEEPEST)));
        assert_eq!(read(DEEPEST + 1), None);
        assert!(read(1).is_some());
    }
}
