//! What a plugin draws over the room. The client moves it with the room: the plugin does not run for that.

use serde::{Deserialize, Serialize};

use crate::color::Color;
use crate::objects::{Look, Tile, User};
use crate::room::{Bot, Furni, FurniId, Index, Pet};
use crate::ui::{Direction, Image};

choices! {
    /// A corner of the room.
    Corner {
        /// Above and on the left.
        TopLeft,
        /// Above and on the right.
        TopRight,
        /// Below and on the left, over the bottom bar.
        BottomLeft,
        /// Below and on the right, over the bottom bar.
        BottomRight,
    }
}

/// What a mark follows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Anchor {
    /// The middle of a tile.
    Tile(Tile),
    /// Above somebody of the room, by their `index`.
    User(i32),
    /// Above a furni, by its `id`.
    Furni(FurniId),
    /// A corner of the room. The marks of the same corner go one below another.
    Corner(Corner),
}

macro_rules! anchors {
    ($($thing:ty => |$name:ident| $anchor:expr),* $(,)?) => {
        $(impl From<$thing> for Anchor {
            fn from($name: $thing) -> Self {
                $anchor
            }
        })*
    };
}

anchors! {
    Tile => |tile| Self::Tile(tile),
    (i32, i32) => |tile| Self::Tile(tile.into()),
    Index => |who| Self::User(who.0),
    &User => |user| Self::User(user.index),
    &Bot => |bot| Self::User(bot.index),
    &Pet => |pet| Self::User(pet.index),
    FurniId => |furni| Self::Furni(furni),
    &Furni => |furni| Self::Furni(furni.id),
    Corner => |corner| Self::Corner(corner),
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum Drawing {
    Text { text: String, color: Color, background: Option<Color> },
    Image(Image),
    Avatar { figure: String, facing: Direction, is_head: bool },
    Line { to: Anchor, color: Color, width: u32 },
    Tile { color: Color },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Mark {
    pub at: Anchor,
    pub drawing: Drawing,
    pub right: i32,
    pub down: i32,
    pub opacity: u8,
}

/// Where a method with `#[overlay]` draws.
#[derive(Debug, Default)]
pub struct Overlay {
    marks: Vec<Mark>,
}

impl Overlay {
    #[doc(hidden)]
    pub fn into_marks(self) -> Vec<Mark> {
        self.marks
    }

    /// Something over a tile: `over.tile((4, 7)).text("Here");`.
    pub fn tile(&mut self, tile: impl Into<Tile>) -> Place<'_> {
        self.at(tile.into())
    }

    /// Something above a user, a bot or a pet, or by its `index`: `over.user(&user).text("Friend");`.
    pub fn user(&mut self, who: impl Into<Index>) -> Place<'_> {
        self.at(who.into())
    }

    /// Something above a furni: `over.furni(&furni).text("Here");`.
    pub fn furni(&mut self, furni: impl Into<FurniId>) -> Place<'_> {
        self.at(furni.into())
    }

    /// Something in a corner of the room, which does not move.
    pub fn corner(&mut self, corner: Corner) -> Place<'_> {
        self.at(corner)
    }

    /// Something that follows any of them.
    pub fn at(&mut self, at: impl Into<Anchor>) -> Place<'_> {
        Place { overlay: self, at: at.into() }
    }
}

/// A place over the room: say what goes there.
#[must_use = "say what goes there"]
pub struct Place<'o> {
    overlay: &'o mut Overlay,
    at: Anchor,
}

impl<'o> Place<'o> {
    fn put(self, drawing: Drawing) -> Shown<'o> {
        let at = self.overlay.marks.len();
        self.overlay.marks.push(Mark { at: self.at, drawing, right: 0, down: 0, opacity: 100 });
        Shown { mark: &mut self.overlay.marks[at] }
    }

    /// A text.
    pub fn text(self, text: impl ToString) -> Shown<'o> {
        self.put(Drawing::Text { text: text.to_string(), color: Color::WHITE, background: None })
    }

    /// A picture of the plugin: `over.tile((4, 7)).image(image!("flag.png"));`.
    pub fn image(self, image: Image) -> Shown<'o> {
        self.put(Drawing::Image(image))
    }

    /// An avatar with this look.
    pub fn avatar(self, look: &Look) -> Shown<'o> {
        self.put(Drawing::Avatar { figure: look.figure.clone(), facing: Direction::SouthEast, is_head: false })
    }

    /// The head of an avatar with this look.
    pub fn head(self, look: &Look) -> Shown<'o> {
        self.put(Drawing::Avatar { figure: look.figure.clone(), facing: Direction::SouthEast, is_head: true })
    }

    /// A line from here to a tile, a user, a furni or a corner: `over.user(&me).line_to(&furni)`.
    pub fn line_to(self, to: impl Into<Anchor>) -> Shown<'o> {
        self.put(Drawing::Line { to: to.into(), color: Color::WHITE, width: 1 })
    }

    /// Paints the floor of the tile.
    pub fn paint(self, color: Color) -> Shown<'o> {
        self.put(Drawing::Tile { color })
    }
}

/// Something that is over the room: how it looks.
pub struct Shown<'o> {
    mark: &'o mut Mark,
}

impl Shown<'_> {
    /// With this colour, for a text, a line or a tile.
    pub fn color(self, with: Color) -> Self {
        if let Drawing::Text { color, .. } | Drawing::Line { color, .. } | Drawing::Tile { color } = &mut self.mark.drawing {
            *color = with;
        }
        self
    }

    /// Paints a box of this colour behind the text.
    pub fn background(self, with: Color) -> Self {
        if let Drawing::Text { background, .. } = &mut self.mark.drawing {
            *background = Some(with);
        }
        self
    }

    /// So many pixels thick, for a line.
    pub fn width(self, pixels: u32) -> Self {
        if let Drawing::Line { width, .. } = &mut self.mark.drawing {
            *width = pixels.clamp(1, 16);
        }
        self
    }

    /// Where an avatar looks.
    pub fn facing(self, to: Direction) -> Self {
        if let Drawing::Avatar { facing, .. } = &mut self.mark.drawing {
            *facing = to;
        }
        self
    }

    /// Moves it some pixels to the right and down, or the other way with negative numbers.
    pub fn moved(self, right: i32, down: i32) -> Self {
        (self.mark.right, self.mark.down) = (right, down);
        self
    }

    /// How much it covers what is behind, from 0 to 100.
    pub fn opacity(self, percent: u8) -> Self {
        self.mark.opacity = percent.min(100);
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_mark_remembers_what_it_follows_and_how_it_looks() {
        let mut over = Overlay::default();
        over.tile((4, 7)).text("Here").color(Color::RED).moved(0, -8);
        over.user(3).line_to(Anchor::User(5)).width(90).opacity(200);
        let marks = over.into_marks();
        assert_eq!((marks[0].at, marks[0].down), (Anchor::Tile(Tile { x: 4, y: 7 }), -8));
        assert!(matches!(marks[0].drawing, Drawing::Text { color: Color::RED, .. }));
        assert!(matches!(marks[1].drawing, Drawing::Line { width: 16, .. }));
        assert_eq!(marks[1].opacity, 100);
    }
}
