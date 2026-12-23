#[derive(Default)]
pub struct Clipboard {
    // On Linux the text belongs to whoever copied it and is gone when this is dropped.
    owner: Option<arboard::Clipboard>,
    pasted: Option<String>,
}

impl Clipboard {
    fn open(&mut self) -> Option<&mut arboard::Clipboard> {
        if self.owner.is_none() {
            self.owner = arboard::Clipboard::new().map_err(|e| log::warn!("clipboard: {e}")).ok();
        }
        self.owner.as_mut()
    }

    pub fn write(&mut self, text: String) {
        if let Some(Err(e)) = self.open().map(|clipboard| clipboard.set_text(text)) {
            log::warn!("clipboard: {e}");
        }
    }

    pub fn request(&mut self) {
        self.pasted = self.open().and_then(|clipboard| clipboard.get_text().ok());
    }

    pub fn take(&mut self) -> Option<String> {
        self.pasted.take().filter(|text| !text.is_empty())
    }
}
