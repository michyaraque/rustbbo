use platform::clipboard::Clipboard;
use plugins::api::ClipboardHost;

use super::Desk;
use crate::modules::client_login::hotel;

fn has_ticket(text: &str) -> bool {
    let is_part = |c: char| c.is_ascii_alphanumeric() || matches!(c, '-' | '.');
    let words = text.split(|c: char| !is_part(c) && c != '/').chain(text.split(|c: char| !is_part(c)));
    words.into_iter().any(|word| hotel::parse_ticket(word).is_some())
}

impl ClipboardHost for Desk<'_, '_> {
    fn write(&mut self, text: &str) {
        self.ctx.state.clipboard = Some(text.to_owned());
    }

    fn read(&mut self) -> Option<String> {
        if !self.kept.is_clicked {
            self.record_blocked("the player has to click in its window to read the clipboard");
            return None;
        }
        let mut clipboard = Clipboard::default();
        clipboard.request();
        clipboard.take().filter(|text| !has_ticket(text))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_copied_ticket_is_never_read() {
        let ticket = "hhes.0123456789abcdef-fixture.V4";
        for text in
            [ticket.to_owned(), format!(" {ticket}\n"), format!("https://example.com/play?ticket={ticket}&x=1"), format!("a/{ticket}")]
        {
            assert!(has_ticket(&text), "{text}");
        }
        assert!(!has_ticket("hd-180-1.ch-210-66") && !has_ticket("https://example.com/a.b"));
    }
}
