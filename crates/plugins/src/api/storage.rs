use serde::Serialize;
use serde::de::DeserializeOwned;

use crate::settings::{complain, from_json, to_json};

/// Files of the plugin, for what is too large for its settings. They live in its own folder and have a common limit of 8 MB.
#[plugin_macros::calls(Storage)]
pub trait StorageHost {
    /// The bytes of a file.
    fn read_bytes(&mut self, name: &str) -> Option<Vec<u8>>;

    /// Writes a whole file. It says whether there was room; a name can have letters, numbers, dashes, dots and `_`.
    fn write_bytes(&mut self, name: &str, bytes: &[u8]) -> bool;

    /// Deletes a file.
    #[while_drawing]
    fn delete(&mut self, name: &str);

    /// The names of the files that are written.
    fn names(&mut self) -> Vec<String>;
}

impl Storage {
    /// Saves a list, a table or anything else under a name: `Storage.save("looks.json", &self.looks)`.
    ///
    /// It says whether there was room.
    pub fn save<T: Serialize + ?Sized>(&self, name: impl ToString, value: &T) -> bool {
        let name = name.to_string();
        match to_json(value) {
            Ok(bytes) => self.write_bytes(name, &bytes),
            Err(error) => {
                complain(&format!("{name} cannot be saved"), &error);
                false
            }
        }
    }

    /// What was saved under a name: `let looks: Vec<Look> = Storage.load("looks.json").unwrap_or_default();`.
    pub fn load<T: DeserializeOwned>(&self, name: impl ToString) -> Option<T> {
        from_json(&self.read_bytes(name)?)
    }
}
