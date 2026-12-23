//! The saved fields of a plugin.

use serde::de::DeserializeOwned;
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use serde_json::{Map, Value};

use crate::program::Part;

mod read;
mod write;

/// Anything as the JSON that `from_json` reads.
pub(crate) fn to_json<T: Serialize + ?Sized>(value: &T) -> Result<Vec<u8>, impl std::error::Error> {
    write::to_value(value).map(|value| value.to_string().into_bytes())
}

pub(crate) fn from_json<T: DeserializeOwned>(json: &[u8]) -> Option<T> {
    read::from_value(&serde_json::from_slice(json).ok()?).ok()
}

/// Says that something is going to be lost: the test fails, and the client writes it in the console of the author.
pub(crate) fn complain(what: &str, why: &impl std::error::Error) {
    let text = format!("{what}: {why}");
    #[cfg(not(target_family = "wasm"))]
    panic!("{text}");
    #[cfg(target_family = "wasm")]
    {
        static SAID: std::sync::Once = std::sync::Once::new();
        SAID.call_once(|| crate::api::Console.log(&text));
    }
}

/// Something a field of a plugin can be saved as: numbers, texts, `bool`, lists, enums with `#[derive(Choice)]`…
#[diagnostic::on_unimplemented(
    message = "`{Self}` cannot be saved with the settings of the plugin",
    label = "this field cannot be saved",
    note = "write `#[skip]` over it if it does not have to be saved",
    note = "an enum can be saved with `#[derive(Clone, Copy, PartialEq, Choice)]`, and a struct with `#[saved]`",
    note = "write `#[part]` over it if it is a part of the plugin"
)]
pub trait Setting: Serialize + DeserializeOwned {}

#[diagnostic::do_not_recommend]
impl<T: Serialize + DeserializeOwned> Setting for T {}

/// Something that has a first value of its own: `0`, `false`, an empty text or list, `None`…
#[diagnostic::on_unimplemented(
    message = "the plugin does not know the first value of a `{Self}`",
    label = "say its first value over this field",
    note = "write it like `#[default(…)]`, with a value of `{Self}` inside"
)]
pub trait First: Default {}

#[diagnostic::do_not_recommend]
impl<T: Default> First for T {}

#[doc(hidden)]
pub fn first<T: First>() -> T {
    T::default()
}

/// The settings of a plugin by the name of their field. One that is missing or has changed its type keeps its first value.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Saved(Map<String, Value>);

impl Saved {
    pub fn read(text: &str) -> Self {
        Self(serde_json::from_str(text).unwrap_or_default())
    }

    pub fn write(&self) -> String {
        serde_json::to_string(&self.0).unwrap_or_default()
    }

    /// What was saved under the name of a field, or under the first one it had before that is there.
    fn named(&self, names: &[&str]) -> Option<&Value> {
        names.iter().find_map(|name| self.0.get(*name))
    }

    #[doc(hidden)]
    pub fn put<T: Setting>(&mut self, name: &str, value: &T) {
        match write::to_value(value) {
            Ok(value) => _ = self.0.insert(name.to_owned(), value),
            Err(error) => complain(&format!("`{name}` cannot be saved"), &error),
        }
    }

    #[doc(hidden)]
    pub fn take<T: DeserializeOwned>(&self, names: &[&str], value: &mut T) {
        if let Some(saved) = self.named(names).and_then(|saved| read::from_value(saved).ok()) {
            *value = saved;
        }
    }

    #[doc(hidden)]
    pub fn put_part<T: Part>(&mut self, name: &str, part: &T) {
        let mut inside = Self::default();
        part.save(&mut inside);
        self.0.insert(name.to_owned(), Value::Object(inside.0));
    }

    #[doc(hidden)]
    pub fn take_part<T: Part>(&self, names: &[&str], part: &mut T) {
        if let Some(Value::Object(inside)) = self.named(names) {
            part.restore(&Self(inside.clone()));
        }
    }
}

/// A struct with `#[saved]`, whose fields are read one by one like the settings of a plugin: one that is new, was taken away or
/// has changed its type does not lose the others.
#[doc(hidden)]
pub trait Kept: Default {
    fn save(&self, saved: &mut Saved);
    fn restore(&mut self, saved: &Saved);
}

#[doc(hidden)]
pub fn keep<T: Kept, S: Serializer>(value: &T, serializer: S) -> Result<S::Ok, S::Error> {
    let mut saved = Saved::default();
    value.save(&mut saved);
    saved.serialize(serializer)
}

#[doc(hidden)]
pub fn kept<'de, T: Kept, D: Deserializer<'de>>(deserializer: D) -> Result<T, D::Error> {
    let saved = Saved::deserialize(deserializer)?;
    let mut value = T::default();
    value.restore(&saved);
    Ok(value)
}

/// The settings of a plugin, or only those of one of its parts, all at once: to share them, to bring them back or to start again.
pub trait Settings: Part {
    /// Every setting as a text: `Clipboard.write(&self.settings());`. To share only some, ask the part that has them:
    /// `self.look.settings()`.
    fn settings(&self) -> String {
        let mut saved = Saved::default();
        self.save(&mut saved);
        saved.write()
    }

    /// Puts the settings of a text that `settings` wrote. It says whether they were settings of this plugin, or of
    /// this part; when they are not, nothing changes.
    fn use_settings(&mut self, text: &str) -> bool {
        let given = Saved::read(text);
        let is_ours = given.0.keys().any(|name| Self::SAVED.contains(&name.as_str()));
        if is_ours {
            self.forget_settings();
            self.restore(&given);
        }
        is_ours
    }

    /// Gives every setting its first value.
    fn forget_settings(&mut self) {
        let mut usual = Saved::default();
        Self::default().save(&mut usual);
        self.restore(&usual);
    }
}

impl<P: Part> Settings for P {}
