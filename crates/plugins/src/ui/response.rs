use std::marker::PhantomData;

use super::{Direction, Image, Kind, TabHead, Widget};
use crate::color::Color;

/// Which widget a `Response` is about.
#[doc(hidden)]
pub mod about {
    pub struct Any;
    pub struct Text;
    pub struct Button;
    pub struct Input;
    pub struct Slider;
    pub struct Number;
    pub struct Avatar;
    pub struct Picture;
    pub struct Pick;
    pub struct List;

    /// What can be in the middle of its line.
    pub trait Centred {}

    impl Centred for Text {}
    impl Centred for Avatar {}
    impl Centred for Picture {}
}

/// A widget that has just been drawn: what else it has, and what the user did with it.
#[derive(Debug)]
pub struct Response<'u, About = about::Any> {
    widget: &'u mut Widget,
    is_touched: bool,
    about: PhantomData<About>,
}

/// A tab that has just been drawn.
#[derive(Debug)]
pub struct Tab<'u> {
    head: Option<&'u mut TabHead>,
}

impl<'u> Tab<'u> {
    pub(super) fn of(widget: Option<&'u mut Widget>) -> Self {
        let heads = widget.and_then(|widget| if let Kind::Tabs { heads, .. } = &mut widget.kind { Some(heads) } else { None });
        Self { head: heads.and_then(|heads| heads.last_mut()) }
    }

    /// Puts a small picture beside its title, of up to 20 by 20: `ui.tab("Keys", |ui| …).icon(image!("keys.png"))`.
    pub fn icon(mut self, image: Image) -> Self {
        if let Some(head) = &mut self.head {
            head.icon = Some(image);
        }
        self
    }

    /// Shows this text while the mouse is over its title.
    pub fn tip(mut self, text: impl ToString) -> Self {
        if let Some(head) = &mut self.head {
            head.tip = text.to_string();
        }
        self
    }
}

impl<'u, About> Response<'u, About> {
    pub(super) fn new(widget: &'u mut Widget, is_touched: bool) -> Self {
        Self { widget, is_touched, about: PhantomData }
    }

    pub(super) fn whole(self) -> Self {
        self.widget.is_whole = true;
        self
    }

    /// Shows this text while the mouse is over it.
    pub fn tip(self, text: impl ToString) -> Self {
        self.widget.tip = text.to_string();
        self
    }

    /// The user has just clicked it. A row or a column that is asked this is one thing: a click on its texts and pictures is one
    /// on it, and its buttons, links, fields and switches go on being clicked on their own.
    pub fn clicked(self) -> bool {
        let is_picture = matches!(
            self.widget.kind,
            Kind::Image(_) | Kind::Avatar { .. } | Kind::Face { .. } | Kind::Furni { .. } | Kind::FurniView { .. } | Kind::Badge { .. }
        );
        self.widget.is_whole |= is_picture || matches!(self.widget.kind, Kind::Row(_) | Kind::Column(_));
        self.is_touched
    }

    /// The user has just changed its value.
    pub fn changed(self) -> bool {
        self.is_touched
    }
}

impl<About: about::Centred> Response<'_, About> {
    /// In the middle of its line, for a text, an avatar or another picture.
    pub fn centred(self) -> Self {
        self.widget.is_centred = true;
        self
    }
}

impl Response<'_, about::Text> {
    /// In bold.
    pub fn bold(self) -> Self {
        self.look(|look| look.is_bold = true)
    }

    /// With small letters, for what matters less.
    pub fn small(self) -> Self {
        self.look(|look| look.is_small = true)
    }

    /// With this colour.
    pub fn color(self, color: Color) -> Self {
        self.look(|look| look.color = Some(color))
    }

    /// Leaning, as the history of the chat writes its times.
    pub fn italic(self) -> Self {
        if let Kind::Text { text, look } = &mut self.widget.kind {
            self.widget.kind = Kind::ItalicText { text: std::mem::take(text), look: *look };
        }
        self
    }

    fn look(self, change: impl FnOnce(&mut super::TextLook)) -> Self {
        if let Kind::Text { look, .. } | Kind::ItalicText { look, .. } = &mut self.widget.kind {
            change(look);
        }
        self
    }
}

impl Response<'_, about::Button> {
    /// Asks the user this question first. It only counts as clicked when they say yes.
    pub fn confirm(self, text: impl ToString) -> Self {
        if let Kind::Button { question, .. } = &mut self.widget.kind {
            *question = text.to_string();
        }
        self
    }
}

impl Response<'_, about::Input> {
    /// What it says while it is empty.
    pub fn placeholder(self, text: impl ToString) -> Self {
        if let Kind::Input { placeholder, .. } = &mut self.widget.kind {
            *placeholder = text.to_string();
        }
        self
    }

    /// The most letters it takes.
    pub fn longest(self, letters: u32) -> Self {
        if let Kind::Input { longest, .. } = &mut self.widget.kind {
            *longest = letters;
        }
        self
    }

    /// Makes room for several lines.
    pub fn lines(self, count: u32) -> Self {
        if let Kind::Input { lines, .. } = &mut self.widget.kind {
            *lines = count.max(1);
        }
        self
    }

    /// Hides what is written, for a password.
    pub fn password(self) -> Self {
        if let Kind::Input { is_secret, .. } = &mut self.widget.kind {
            *is_secret = true;
        }
        self
    }
}

impl Response<'_, about::Number> {
    /// How many decimals it has. A whole number has none and the others have two.
    pub fn decimals(self, count: u32) -> Self {
        if let Kind::Number { decimals, .. } = &mut self.widget.kind {
            *decimals = count;
        }
        self
    }

    /// Adds two arrows inside of the field, which add or take this much.
    pub fn step(self, size: f64) -> Self {
        if let Kind::Number { step, .. } = &mut self.widget.kind {
            *step = size;
        }
        self
    }
}

impl Response<'_, about::Pick> {
    /// What the menu says for none of them.
    pub fn none(self, text: impl ToString) -> Self {
        if let Kind::Choice { options, .. } = &mut self.widget.kind
            && let Some(none) = options.first_mut()
        {
            *none = text.to_string();
        }
        self
    }
}

impl Response<'_, about::Slider> {
    /// The distance between two values.
    pub fn step(self, size: f64) -> Self {
        if let Kind::Slider { step, .. } = &mut self.widget.kind {
            *step = size.max(0.0);
        }
        self
    }
}

impl Response<'_, about::List> {
    /// Opens it at its end, and keeps it there as rows arrive, until the player scrolls up: for a chat or a log, with the newest
    /// at the bottom.
    pub fn from_bottom(self) -> Self {
        if let Kind::List { height, rows } = &mut self.widget.kind {
            self.widget.kind = Kind::ListFromBottom { height: *height, rows: std::mem::take(rows) };
        }
        self
    }

    /// The player has just scrolled a list that starts at the bottom up to its top: the moment to put older rows above, which
    /// appear without moving what the player reads.
    pub fn reached_top(self) -> bool {
        self.is_touched
    }
}

impl Response<'_, about::Avatar> {
    /// Where it looks.
    pub fn facing(self, to: Direction) -> Self {
        if let Kind::Avatar { facing, .. } = &mut self.widget.kind {
            *facing = to;
        }
        self
    }

    /// Only the head.
    pub fn head(self) -> Self {
        if let Kind::Avatar { is_head, .. } = &mut self.widget.kind {
            *is_head = true;
        }
        self
    }

    /// Only the face, as small as the chat shows it beside what somebody says: for a line of a chat or a log.
    pub fn face(self) -> Self {
        if let Kind::Avatar { figure, .. } = &mut self.widget.kind {
            self.widget.kind = Kind::Face { figure: std::mem::take(figure) };
        }
        self
    }
}
