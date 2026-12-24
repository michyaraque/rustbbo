use crate::windows::Page;

/// The windows and the questions.
#[plugin_macros::calls(Windows)]
pub trait WindowsHost {
    /// Opens a window of the client. `Page::Inventory.open()` does the same.
    fn open_page(&mut self, page: Page);

    /// Closes a window of the client. `Page::Inventory.close()` does the same.
    #[while_drawing]
    fn close_page(&mut self, page: Page);

    /// Whether a window of the client is open. `Page::Inventory.is_open()` does the same.
    fn is_page_open(&mut self, page: Page) -> bool;

    /// Shows or hides a window of the plugin, by its name. `Self::PANEL.open()` does the same.
    #[while_drawing]
    fn show(&mut self, window: &str, shown: bool);

    /// Asks a question that is answered with yes or no. The answer arrives in the event `answered`.
    fn confirm(&mut self, question: &str);

    /// Asks the user to write something, with this text already there. It arrives in the event `answered`.
    fn ask(&mut self, question: &str, first: &str);

    /// Lets a window of the client open always. `Page::FurniList.unlock()` does the same.
    fn unlock_page(&mut self, page: Page);

    /// Gives a window of the client its conditions back. `Page::FurniList.lock()` does the same.
    fn lock_page(&mut self, page: Page);
}
