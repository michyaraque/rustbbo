use serde::Serialize;

use crate::settings::complain;

/// Something that can be sent to a page as JSON.
#[doc(hidden)]
#[diagnostic::on_unimplemented(
    message = "`{Self}` cannot be sent to a page",
    label = "this cannot be written as JSON",
    note = "write `#[saved]` over your struct: it needs nothing else in Cargo.toml"
)]
pub trait Sent: Serialize {}

#[diagnostic::do_not_recommend]
impl<T: Serialize + ?Sized> Sent for T {}

/// Pages of the internet. Only those of the hosts written in the permission `web` of its `Cargo.toml`, with `https`.
#[plugin_macros::calls(Web)]
pub trait WebHost {
    /// Asks for a page. What it answers arrives in the event `web_page`.
    #[needs(Web)]
    #[while_drawing]
    fn ask(&mut self, address: &str);

    /// Sends a text of JSON to a page. `Web.send(address, &value)` is easier.
    #[needs(Web)]
    fn send_json(&mut self, address: &str, json: &str);

    /// Opens a page in the browser of the computer, if the player accepts it. It can be of any host, with `https` or `http`.
    fn open(&mut self, address: &str);
}

impl Web {
    /// Sends something to a page as JSON. What it answers arrives in the event `web_page`.
    #[track_caller]
    pub fn send<T: Sent + ?Sized>(&self, address: impl ToString, value: &T) {
        match serde_json::to_string(value) {
            Ok(json) => self.send_json(address, &json),
            Err(error) => complain(&format!("this cannot be sent to {}", address.to_string()), &error),
        }
    }
}
