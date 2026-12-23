use std::borrow::Cow;

use super::Choice;
use crate::api::Friend;
use crate::objects::{Effect, HandItem, User};

/// Something with a name, which a menu can show: `ui.pick`.
pub trait Named {
    /// How it reads in a menu.
    fn name(&self) -> Cow<'_, str>;
}

impl<T: Choice> Named for T {
    fn name(&self) -> Cow<'_, str> {
        self.label()
    }
}

impl Named for String {
    fn name(&self) -> Cow<'_, str> {
        self.as_str().into()
    }
}

macro_rules! named {
    ($($thing:ident),*) => {
        $(impl Named for $thing {
            fn name(&self) -> Cow<'_, str> {
                self.name.as_str().into()
            }
        })*
    };
}

named!(Effect, Friend, HandItem, User);
