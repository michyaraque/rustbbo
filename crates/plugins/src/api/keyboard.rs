use crate::keys::Modifier;

/// The keyboard.
#[plugin_macros::calls(Keyboard)]
pub trait KeyboardHost {
    /// Whether Ctrl, Alt or Shift is held now.
    fn is_held(&mut self, key: Modifier) -> bool;

    /// Whether you are writing in the chat or in a field. No key reaches a plugin meanwhile.
    fn is_writing(&mut self) -> bool;
}

impl Modifier {
    /// Whether it is held now: `Modifier::Shift.is_held()`.
    pub fn is_held(self) -> bool {
        Keyboard.is_held(self)
    }
}
