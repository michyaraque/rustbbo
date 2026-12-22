use std::cell::RefCell;
use std::rc::Rc;

use wasm_bindgen_futures::JsFuture;

use super::task;

#[derive(Debug, Default)]
pub struct Clipboard {
    pasted: Rc<RefCell<Option<String>>>,
}

fn browser_clipboard() -> Option<web_sys::Clipboard> {
    let window = web_sys::window().filter(web_sys::Window::is_secure_context)?;
    Some(window.navigator().clipboard())
}

impl Clipboard {
    pub fn write(&mut self, text: String) {
        let Some(clipboard) = browser_clipboard() else { return };
        task::spawn("clipboard-write", async move || {
            if let Err(e) = JsFuture::from(clipboard.write_text(&text)).await {
                log::warn!("clipboard not written: {}", super::reason(&e));
            }
        });
    }

    pub fn request(&mut self) {
        let Some(clipboard) = browser_clipboard() else { return };
        let pasted = self.pasted.clone();
        task::spawn("clipboard-read", async move || match JsFuture::from(clipboard.read_text()).await {
            Ok(text) => *pasted.borrow_mut() = text.as_string(),
            Err(e) => log::warn!("clipboard not read: {}", super::reason(&e)),
        });
    }

    pub fn take(&mut self) -> Option<String> {
        self.pasted.borrow_mut().take().filter(|text| !text.is_empty())
    }
}
