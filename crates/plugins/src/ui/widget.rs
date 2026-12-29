use std::borrow::Cow;
use std::cell::Cell;

use serde::de::Error;
use serde::{Deserialize, Deserializer, Serialize};

use super::Direction;
use super::canvas::{CanvasLook, CanvasTouch, Gesture, Sight};
use super::slot::SlotTouch;
use crate::color::Color;
use crate::keys::Shortcut;
use crate::room::FurniLook;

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
    /// Whether it is clicked as one thing, with all that is inside. Only for rows, columns and pictures.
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
    Number {
        label: String,
        value: f64,
        least: f64,
        most: f64,
        decimals: u32,
        /// How much its arrows add or take. It has none when it is 0.
        step: f64,
    },
    Slot(SlotLook),
    FurniView {
        name: String,
        look: FurniLook,
    },
    /// It goes over what is drawn before it.
    Popup(#[serde(deserialize_with = "shallow")] Vec<Widget>),
    /// It has no picture: a right click on what is drawn before it touches this.
    RightClick,
    Canvas(CanvasLook),
    /// It has no picture: the colour of the frame of the window.
    Frame(Color),
    /// It has no picture: a key that is pressed while the pointer is over the window touches this.
    Key(Shortcut),
    /// It has no picture: the window fades to its new look when this is not the one of the last time.
    Fade(u32),
    ListFromBottom {
        height: u32,
        #[serde(deserialize_with = "shallow")]
        rows: Vec<Widget>,
    },
    /// The face of somebody, as the chat shows it beside what they say.
    Face {
        figure: String,
    },
    /// A text written leaning.
    ItalicText {
        text: String,
        look: TextLook,
    },
}

/// What a slot of `ui.slot` shows in the middle.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum SlotPicture {
    Image(Image),
    Furni(String),
    Badge(String),
    Head(String),
    FurniView(String, FurniLook),
}

/// What a slot of `ui.slot` has.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SlotLook {
    pub number: u32,
    pub picture: Option<SlotPicture>,
    pub label: String,
    pub count: Option<u32>,
    pub mark: Option<Image>,
    /// The one of a furni that can be painted.
    pub color: Option<Color>,
    pub is_active: bool,
}

/// A number as a field shows it.
pub fn number_text(value: f64, decimals: u32) -> String {
    format!("{value:.*}", decimals as usize)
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
            | Self::ListFromBottom { rows: inside, .. }
            | Self::Group { inside, .. }
            | Self::Tabs { body: inside, .. }
            | Self::Popup(inside) => inside,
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
            | Self::ListFromBottom { rows: inside, .. }
            | Self::Group { inside, .. }
            | Self::Tabs { body: inside, .. }
            | Self::Popup(inside) => Some(inside),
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
    Button {
        text: Option<String>,
        is_active: bool,
    },
    Canvas(CanvasLook),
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
    /// Only for a slot.
    Slot(SlotTouch),
    /// Only for a canvas.
    Canvas(CanvasTouch),
    /// Only for a canvas that says how it is seen.
    Seen(Sight),
    /// Only for a key of a window.
    Key,
}

impl Touch {
    /// Whether the player has clicked something, and not only moved the pointer, turned the wheel or written.
    pub fn is_a_click(&self) -> bool {
        match &self.change {
            Change::Text(_) | Change::Seen(_) | Change::Key => false,
            Change::Canvas(touch) => {
                matches!(touch.gesture, Gesture::Released | Gesture::Clicked | Gesture::RightClicked)
            }
            _ => true,
        }
    }

    /// Whether the player has done something on purpose, and it is not only that the pointer went by.
    pub fn is_on_purpose(&self) -> bool {
        match &self.change {
            Change::Seen(_) => false,
            Change::Canvas(touch) => !matches!(touch.gesture, Gesture::Hovered | Gesture::Left),
            _ => true,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::room::Held;

    #[test]
    fn a_pointer_that_goes_by_is_not_a_click() {
        let of = |change| {
            let touch = Touch { id: 1, change };
            (touch.is_a_click(), touch.is_on_purpose())
        };
        let canvas = |gesture| of(Change::Canvas(CanvasTouch::passing(gesture, (1, 1).into(), None, Held::default())));
        assert_eq!([Gesture::Released, Gesture::Clicked, Gesture::RightClicked].map(canvas), [(true, true); 3]);
        assert_eq!([Gesture::Hovered, Gesture::Left].map(canvas), [(false, false); 2]);
        assert_eq!([Gesture::Pressed, Gesture::Dragged, Gesture::Wheel(1)].map(canvas), [(false, true); 3], "each press is one click, when it ends");
        assert_eq!((of(Change::Seen(Sight::default())), of(Change::Key)), ((false, false), (false, true)));
        assert_eq!((of(Change::Clicked), of(Change::Text(String::new()))), ((true, true), (false, true)));
    }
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
