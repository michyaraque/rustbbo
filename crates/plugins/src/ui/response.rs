use std::marker::PhantomData;

use super::{AvatarPose, AvatarSize, Direction, Image, Kind, TabHead, Widget};
use crate::api::{Expression, Posture, Sign};
use crate::color::Color;
use crate::objects::Dance;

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
    pub struct Item;
    pub struct Alert;
    pub struct Rich;
    pub struct Clothes;
    pub struct Header;
    pub struct Boxed;
    pub struct Across;

    /// What can be in the middle of its line.
    pub trait Centred {}

    impl Centred for Text {}
    impl Centred for Avatar {}
    impl Centred for Picture {}
    impl Centred for Rich {}

    /// What is scrolled when it does not fit.
    pub trait Scrolled {}

    impl Scrolled for List {}
    impl Scrolled for Clothes {}
    impl Scrolled for Across {}

    /// What can have a line under it.
    pub trait Noted {}

    impl Noted for Any {}
    impl Noted for Input {}
    impl Noted for Slider {}
    impl Noted for Number {}
    impl Noted for Pick {}
}

/// A widget that has just been drawn: what else it has, and what the user did with it.
#[derive(Debug)]
pub struct Response<'u, About = about::Any> {
    pub(super) widget: &'u mut Widget,
    pub(super) is_touched: bool,
    pub(super) is_submitted: bool,
    pub(super) about: PhantomData<About>,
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
        Self { widget, is_touched, is_submitted: false, about: PhantomData }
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
            Kind::Image(_) | Kind::Avatar { .. } | Kind::PosedAvatar { .. } | Kind::Face { .. } | Kind::Furni { .. } | Kind::FurniView { .. } | Kind::Badge { .. }
        );
        self.widget.is_whole |= is_picture || matches!(self.widget.kind, Kind::Row(_) | Kind::Column(_) | Kind::Item { .. } | Kind::Box { .. });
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

impl Response<'_, about::Header> {
    /// The colour of the band, instead of the one of the frame but darker.
    pub fn color(self, color: Color) -> Self {
        if let Kind::Header { color: chosen, .. } = &mut self.widget.kind {
            *chosen = Some(color);
        }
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
        if let Kind::Button { question, .. } | Kind::DressedButton { question, .. } = &mut self.widget.kind {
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

    /// The user has just pressed Enter in it, which goes on being written so that you can empty it for the next one:
    /// `if ui.input("Add", &mut self.new).submitted() { self.things.push(std::mem::take(&mut self.new)); }`.
    pub fn submitted(self) -> bool {
        let id = self.widget.id;
        let is_enabled = self.widget.is_enabled;
        let around = Widget { is_enabled, ..Widget::new(id, Kind::Submits(Vec::with_capacity(1))) };
        let field = std::mem::replace(self.widget, around);
        if let Kind::Submits(inside) = &mut self.widget.kind {
            inside.push(field);
        }
        self.is_submitted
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
        match &mut self.widget.kind {
            Kind::List { height, rows } => {
                self.widget.kind = Kind::ListFromBottom { height: *height, rows: std::mem::take(rows) };
            }
            Kind::ListFill { is_from_bottom, .. } => *is_from_bottom = true,
            _ => {}
        }
        self
    }

    /// Makes it as high as there is room left in the window, when the window has a height or can be resized. The height it was
    /// given is the least it has.
    pub fn stretch(self) -> Self {
        let taken = std::mem::replace(&mut self.widget.kind, Kind::Separator);
        self.widget.kind = match taken {
            Kind::List { height, rows } => Kind::ListFill { height, is_from_bottom: false, rows },
            Kind::ListFromBottom { height, rows } => Kind::ListFill { height, is_from_bottom: true, rows },
            other => other,
        };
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
        if let Kind::Avatar { facing, .. } | Kind::PosedAvatar { facing, .. } = &mut self.widget.kind {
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

    fn changed_by(self, change: impl FnOnce(&mut AvatarSize, &mut AvatarPose)) -> Self {
        if let Kind::Avatar { figure, facing, is_head: false } = &mut self.widget.kind {
            let (size, pose) = Default::default();
            self.widget.kind = Kind::PosedAvatar { figure: std::mem::take(figure), facing: *facing, size, pose };
        }
        if let Kind::PosedAvatar { size, pose, .. } = &mut self.widget.kind {
            change(size, pose);
        }
        self
    }

    /// Twice as large and with its shadow, as in the editor of looks.
    pub fn large(self) -> Self {
        self.changed_by(|size, _| *size = AvatarSize::Large)
    }

    /// Half as large, as in a wardrobe or a list of many.
    pub fn small(self) -> Self {
        self.changed_by(|size, _| *size = AvatarSize::Small)
    }

    /// With an effect, by its number: `ui.avatar(&look).effect(effect.number)`.
    pub fn effect(self, number: u32) -> Self {
        self.changed_by(|_, pose| pose.effect = Some(number).filter(|&number| number > 0))
    }

    /// With something in its hand, by its number: `ui.avatar(&look).holding(item.number)`.
    pub fn holding(self, number: u32) -> Self {
        self.changed_by(|_, pose| pose.hand_item = Some(number).filter(|&number| number > 0))
    }

    /// Dancing.
    pub fn dancing(self, dance: Dance) -> Self {
        self.changed_by(|_, pose| pose.dance = Some(dance).filter(|&dance| dance != Dance::Stop))
    }

    /// Holding up a sign.
    pub fn sign(self, sign: Sign) -> Self {
        self.changed_by(|_, pose| pose.sign = Some(sign))
    }

    /// Making a gesture, again and again.
    pub fn expression(self, expression: Expression) -> Self {
        self.changed_by(|_, pose| pose.expression = Some(expression))
    }

    /// Standing up or sitting down.
    pub fn posture(self, posture: Posture) -> Self {
        self.changed_by(|_, pose| pose.posture = Some(posture).filter(|&posture| posture != Posture::Stand))
    }

    /// Only the face, as small as the chat shows it beside what somebody says: for a line of a chat or a log.
    pub fn face(self) -> Self {
        if let Kind::Avatar { figure, .. } = &mut self.widget.kind {
            self.widget.kind = Kind::Face { figure: std::mem::take(figure) };
        }
        self
    }
}
