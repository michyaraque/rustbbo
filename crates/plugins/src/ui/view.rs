//! Views of the plugin written in HTML and CSS. `#[view("panel.html")]` gives a struct a field for each `id`.

use std::borrow::Cow;

use super::{Change, Choice, Image, Kind, Part, PartValue, Ui};

/// A view of the plugin written in HTML. Written by `#[view("panel.html")]`.
pub trait ViewFile: Sized {
    #[doc(hidden)]
    const FILE: &'static str;

    #[doc(hidden)]
    fn build(parts: &mut Parts) -> Self;

    #[doc(hidden)]
    fn finish(self) -> Vec<Part>;
}

#[doc(hidden)]
pub struct Parts<'p> {
    next: &'p mut dyn FnMut() -> (u32, Option<Change>),
}

#[derive(Debug)]
struct Element {
    part: Part,
    change: Option<Change>,
}

impl Element {
    fn is_clicked(&self) -> bool {
        self.change.is_some()
    }
}

macro_rules! parts {
    ($($(#[$about:meta])* $name:ident),*) => {
        $($(#[$about])*
        #[derive(Debug)]
        pub struct $name(Element);

        impl $name {
            #[doc(hidden)]
            pub fn next(parts: &mut Parts, name: &'static str) -> Self {
                let (id, change) = (parts.next)();
                let part = Part { id, name: Cow::Borrowed(name), is_shown: true, is_enabled: true, value: PartValue::AsWritten };
                Self(Element { part, change })
            }

            #[doc(hidden)]
            pub fn finish(self) -> Part {
                self.0.part
            }

            /// Shows it only while the condition is true.
            pub fn show(&mut self, condition: bool) {
                self.0.part.is_shown = condition;
            }

            /// Lets the user touch it only while the condition is true.
            pub fn enable(&mut self, condition: bool) {
                self.0.part.is_enabled = condition;
            }

            /// The user has just clicked it.
            pub fn clicked(&self) -> bool {
                self.0.is_clicked()
            }
        })*
    };
}

parts! {
    /// A text of the view.
    TextPart,
    /// A button or a link of the view.
    ButtonPart,
    /// A field of the view to write a text.
    FieldPart,
    /// A switch of the view.
    TogglePart,
    /// A drop-down menu of the view.
    MenuPart,
    /// A picture of the view.
    ImagePart,
    /// A part of the view with other elements inside.
    SectionPart
}

impl TextPart {
    /// Writes something else in it.
    pub fn text(&mut self, text: impl ToString) {
        self.0.part.value = PartValue::Text(text.to_string());
    }
}

impl ButtonPart {
    /// Writes something else in it.
    pub fn text(&mut self, text: impl ToString) {
        self.0.part.value = PartValue::Text(text.to_string());
    }
}

impl FieldPart {
    /// Ties it to a value. It says whether the user has just changed it.
    pub fn input(&mut self, value: &mut String) -> bool {
        let is_changed = if let Some(Change::Text(text)) = self.0.change.take() {
            *value = text;
            true
        } else {
            false
        };
        self.0.part.value = PartValue::Field(value.clone());
        is_changed
    }
}

impl TogglePart {
    /// Ties it to a value. It says whether the user has just changed it.
    pub fn toggle(&mut self, value: &mut bool) -> bool {
        let is_changed = self.0.change.take().is_some();
        *value ^= is_changed;
        self.0.part.value = PartValue::IsOn(*value);
        is_changed
    }
}

impl MenuPart {
    /// Ties it to an enum. It says whether the user has just picked another value.
    pub fn choice<T: Choice>(&mut self, value: &mut T) -> bool {
        let picked = match self.0.change.take() {
            Some(Change::Picked(index)) => T::OPTIONS.get(index as usize),
            _ => None,
        };
        if let Some(&picked) = picked {
            *value = picked;
        }
        let chosen = T::OPTIONS.iter().position(|option| option == value).map(|index| index as u32);
        self.0.part.value = PartValue::Picked { options: T::OPTIONS.iter().map(|option| option.label().into_owned()).collect(), chosen };
        picked.is_some()
    }
}

impl ImagePart {
    /// Shows another picture of the plugin.
    pub fn image(&mut self, image: Image) {
        self.0.part.value = PartValue::Image(image);
    }
}

impl Ui<'_> {
    /// Draws a view of the plugin written in HTML: `ui.view(|panel: &mut Panel| panel.name.input(&mut self.name));`.
    pub fn view<V: ViewFile, R>(&mut self, fill: impl FnOnce(&mut V) -> R) -> R {
        let id = self.scope.next();
        let (parts, result) = self.scoped(id, |ui| {
            let mut view = V::build(&mut Parts { next: &mut || ui.touched() });
            let result = fill(&mut view);
            (view.finish(), result)
        });
        self.put::<()>(id, Kind::View { file: Cow::Borrowed(V::FILE), parts }, false);
        result
    }
}
