use std::ops::RangeInclusive;

use super::{Change, Choice, Direction, Image, Kind, Named, Number, Response, TextLook, Ui, about};
use crate::color::Color;
use crate::objects::Look;

/// The choice of a menu that is no choice.
const NONE: &str = "None";

impl Ui<'_> {
    /// A paragraph.
    pub fn text(&mut self, text: impl ToString) -> Response<'_, about::Text> {
        let id = self.scope.next();
        self.put(id, Kind::Text { text: text.to_string(), look: TextLook::default() }, false)
    }

    /// The title of a section.
    pub fn title(&mut self, text: impl ToString) {
        let id = self.scope.next();
        self.put::<()>(id, Kind::Title(text.to_string()), false);
    }

    /// A line between two sections.
    pub fn separator(&mut self) {
        let id = self.scope.next();
        self.put::<()>(id, Kind::Separator, false);
    }

    /// An empty space of so many pixels.
    pub fn space(&mut self, pixels: u32) {
        let id = self.scope.next();
        self.put::<()>(id, Kind::Space(pixels), false);
    }

    /// A button: `if ui.button("Reset").clicked() { … }`.
    #[must_use = "ask it whether it was clicked"]
    pub fn button(&mut self, label: impl ToString) -> Response<'_, about::Button> {
        let (id, change) = self.touched();
        self.put(id, Kind::Button { label: label.to_string(), question: String::new() }, change.is_some())
    }

    /// A text that can be clicked.
    #[must_use = "ask it whether it was clicked"]
    pub fn link(&mut self, label: impl ToString) -> Response<'_> {
        let (id, change) = self.touched();
        self.put(id, Kind::Link(label.to_string()), change.is_some())
    }

    /// A switch that turns the value on and off.
    pub fn toggle(&mut self, label: impl ToString, value: &mut bool) -> Response<'_> {
        let (id, change) = self.touched();
        *value ^= change.is_some();
        self.put(id, Kind::Toggle { label: label.to_string(), is_on: *value }, change.is_some())
    }

    /// A field to write a text.
    pub fn input(&mut self, label: impl ToString, value: &mut String) -> Response<'_, about::Input> {
        let (id, change) = self.touched();
        let is_touched = if let Some(Change::Text(text)) = change {
            *value = text;
            true
        } else {
            false
        };
        let kind = Kind::Input {
            label: label.to_string(),
            value: value.clone(),
            placeholder: String::new(),
            longest: 0,
            lines: 1,
            is_secret: false,
        };
        self.put(id, kind, is_touched)
    }

    /// A slider for a number between two others.
    pub fn slider<N: Number>(&mut self, label: impl ToString, value: &mut N, range: RangeInclusive<N>) -> Response<'_, about::Slider> {
        let (id, change) = self.touched();
        let (least, most) = (range.start().to_f64(), range.end().to_f64());
        let is_touched = if let Some(Change::Number(number)) = change {
            *value = N::from_f64(number.max(least).min(most));
            true
        } else {
            false
        };
        self.put(id, Kind::Slider { label: label.to_string(), value: value.to_f64(), least, most, step: N::STEP }, is_touched)
    }

    /// A menu to pick one of an enum: yours with `#[derive(Choice)]`, or one of the client such as `Sound`.
    pub fn choice<T: Choice>(&mut self, label: impl ToString, value: &mut T) -> Response<'_> {
        let (id, options, chosen, is_touched) = self.chosen(value);
        self.put(id, Kind::Choice { label: label.to_string(), options, chosen }, is_touched)
    }

    /// Shows every value of an enum at once, to pick one. For more than four, `choice` is shorter.
    pub fn radio<T: Choice>(&mut self, label: impl ToString, value: &mut T) -> Response<'_> {
        let (id, options, chosen, is_touched) = self.chosen(value);
        self.put(id, Kind::Radio { label: label.to_string(), options, chosen }, is_touched)
    }

    fn chosen<T: Choice>(&mut self, value: &mut T) -> (u32, Vec<String>, Option<u32>, bool) {
        let (id, change) = self.touched();
        let is_touched = pick(change, value, T::OPTIONS);
        let options = T::OPTIONS.iter().map(|option| option.label().into_owned()).collect();
        (id, options, place(value, T::OPTIONS), is_touched)
    }

    /// A menu to pick one of some texts that are only known while it runs, such as names. The value is the text.
    pub fn pick_text(&mut self, label: impl ToString, value: &mut String, options: &[String]) -> Response<'_> {
        let (id, change) = self.touched();
        let is_touched = pick(change, value, options);
        self.put(id, Kind::Choice { label: label.to_string(), options: options.to_vec(), chosen: place(value, options) }, is_touched)
    }

    /// A menu to pick one of some things that have a name, or none: `ui.pick("Effect", &mut self.effect, &Effect::all())`.
    pub fn pick<T: Named + Clone>(&mut self, label: impl ToString, value: &mut Option<T>, things: &[T]) -> Response<'_, about::Pick> {
        let (id, change) = self.touched();
        let is_touched = if let Some(Change::Picked(index)) = change {
            *value = (index as usize).checked_sub(1).and_then(|index| things.get(index)).cloned();
            true
        } else {
            false
        };
        let options = std::iter::once(NONE.to_owned()).chain(things.iter().map(|thing| thing.name().into_owned())).collect();
        let place = |value: &T| things.iter().position(|thing| thing.name() == value.name()).map(|index| index as u32 + 1);
        let chosen = value.as_ref().map_or(Some(0), place);
        self.put(id, Kind::Choice { label: label.to_string(), options, chosen }, is_touched)
    }

    /// A colour the user can change.
    pub fn color(&mut self, label: impl ToString, value: &mut Color) -> Response<'_> {
        let (id, change) = self.touched();
        let is_touched = if let Some(Change::Color(color)) = change {
            *value = color;
            true
        } else {
            false
        };
        self.put(id, Kind::Color { label: label.to_string(), value: *value }, is_touched)
    }

    /// A bar that fills up, from `0.0` to `1.0`.
    pub fn progress(&mut self, label: impl ToString, part: f32) -> Response<'_> {
        let id = self.scope.next();
        self.put(id, Kind::Progress { label: label.to_string(), part: part.clamp(0.0, 1.0) }, false)
    }

    /// A picture of the plugin, which can be clicked: `ui.image(image!("icon.png"))`.
    pub fn image(&mut self, image: Image) -> Response<'_, about::Picture> {
        let (id, change) = self.touched();
        self.put(id, Kind::Image(image), change.is_some())
    }

    /// An avatar with this look, which can be clicked: `ui.avatar(&user.look)`.
    pub fn avatar(&mut self, look: &Look) -> Response<'_, about::Avatar> {
        let (id, change) = self.touched();
        let kind = Kind::Avatar { figure: look.figure.clone(), facing: Direction::SouthEast, is_head: false };
        self.put(id, kind, change.is_some())
    }

    /// The icon of a furni by its name in the furni list, which can be clicked.
    pub fn furni_icon(&mut self, name: impl ToString) -> Response<'_, about::Picture> {
        let (id, change) = self.touched();
        self.put(id, Kind::Furni { name: name.to_string() }, change.is_some())
    }

    /// A badge by its code, which can be clicked.
    pub fn badge(&mut self, code: impl ToString) -> Response<'_, about::Picture> {
        let (id, change) = self.touched();
        self.put(id, Kind::Badge { code: code.to_string() }, change.is_some())
    }
}

fn pick<T: Clone>(change: Option<Change>, value: &mut T, options: &[T]) -> bool {
    let Some(Change::Picked(index)) = change else { return false };
    let Some(picked) = options.get(index as usize) else { return false };
    *value = picked.clone();
    true
}

fn place<T: PartialEq>(value: &T, options: &[T]) -> Option<u32> {
    options.iter().position(|option| option == value).map(|index| index as u32)
}
