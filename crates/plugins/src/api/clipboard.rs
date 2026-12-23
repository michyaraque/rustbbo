/// The clipboard of the computer.
#[plugin_macros::calls(Clipboard)]
pub trait ClipboardHost {
    /// Copies a text.
    #[needs(Clipboard)]
    fn write(&mut self, text: &str);

    /// The copied text. Only right after the user clicks something in a window of the plugin: any other time there is nothing.
    #[needs(ReadClipboard)]
    fn read(&mut self) -> Option<String>;
}
