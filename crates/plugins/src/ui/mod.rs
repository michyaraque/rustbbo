//! The interface of a plugin. A view is a method that draws it from top to bottom, and runs again when something changes.

mod arrange;
mod choice;
mod controls;
mod named;
mod number;
mod response;
mod view;
mod widget;

use std::cell::Cell;
use std::collections::BTreeMap;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::rc::Rc;

pub use self::choice::Choice;
#[doc(hidden)]
pub use self::choice::words;
pub use self::named::Named;
pub use self::number::Number;
pub use self::response::{Response, Tab, about};
#[doc(hidden)]
pub use self::view::Parts;
pub use self::view::{ButtonPart, FieldPart, ImagePart, MenuPart, SectionPart, TextPart, TogglePart, ViewFile};
pub use self::widget::{Change, Image, Kind, Part, PartValue, TabHead, TextLook, Touch, Widget};
pub use crate::room::Direction;

const SCOPED: u32 = 1 << 31;

/// What a view remembers between two drawings.
#[doc(hidden)]
#[derive(Debug, Default)]
pub struct Memory {
    tabs: BTreeMap<u32, u32>,
}

#[derive(Debug, Clone, Copy, Default)]
struct Scope {
    seed: u32,
    next: u32,
}

fn seed(of: impl Hash) -> u32 {
    let mut hasher = DefaultHasher::new();
    of.hash(&mut hasher);
    hasher.finish() as u32 | SCOPED
}

/// The scope things are drawn in. It is shared so that it can be put back while something drawn inside of it is still lent.
#[derive(Debug, Clone, Default)]
struct Scopes(Rc<Cell<Scope>>);

impl Scopes {
    fn next(&self) -> u32 {
        let Scope { seed: own, next } = self.0.get();
        self.0.set(Scope { seed: own, next: next + 1 });
        if own == 0 { next } else { seed((own, next)) }
    }

    fn inside(&self, key: impl Hash) -> Scope {
        Scope { seed: seed((self.0.get().seed, key)), next: 0 }
    }
}

/// Where a view draws.
pub struct Ui<'a> {
    widgets: Vec<Widget>,
    scope: Scopes,
    is_enabled: bool,
    touch: Option<Touch>,
    memory: &'a mut Memory,
    wanted: Option<String>,
}

impl<'a> Ui<'a> {
    #[doc(hidden)]
    pub fn draw(memory: &'a mut Memory, touch: Option<Touch>, view: impl FnOnce(&mut Self)) -> Vec<Widget> {
        let mut ui = Self { widgets: Vec::new(), scope: Scopes::default(), is_enabled: true, touch, memory, wanted: None };
        view(&mut ui);
        ui.widgets
    }

    fn touched(&mut self) -> (u32, Option<Change>) {
        let id = self.scope.next();
        let touch = self.touch.take_if(|touch| touch.id == id);
        (id, touch.filter(|_| self.is_enabled).map(|touch| touch.change))
    }

    fn put<About>(&mut self, id: u32, kind: Kind, is_touched: bool) -> Response<'_, About> {
        let at = self.widgets.len();
        self.widgets.push(Widget { is_enabled: self.is_enabled, ..Widget::new(id, kind) });
        Response::new(&mut self.widgets[at], is_touched)
    }

    fn inside(&mut self, view: impl FnOnce(&mut Self)) -> Vec<Widget> {
        let outside = std::mem::take(&mut self.widgets);
        view(self);
        std::mem::replace(&mut self.widgets, outside)
    }

    fn scoped<'u, R>(&'u mut self, key: impl Hash, view: impl FnOnce(&'u mut Self) -> R) -> R {
        let scopes = self.scope.clone();
        let outside = scopes.0.replace(scopes.inside(key));
        let result = view(self);
        scopes.0.set(outside);
        result
    }
}

#[cfg(test)]
mod tests;
