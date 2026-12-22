#[derive(Debug, Default)]
pub struct Clipboard {
    pasted: Option<String>,
}

impl Clipboard {
    pub fn write(&mut self, text: String) {
        let _ = arboard::Clipboard::new().and_then(|mut c| c.set_text(text));
    }

    pub fn request(&mut self) {
        self.pasted = arboard::Clipboard::new().and_then(|mut c| c.get_text()).ok();
    }

    pub fn take(&mut self) -> Option<String> {
        self.pasted.take().filter(|text| !text.is_empty())
    }
}
