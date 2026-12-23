use crate::packets::{Outgoing, PacketName};

/// The messages between the client and the hotel. Use it only for what the rest of the API does not reach.
#[plugin_macros::calls(Packets)]
pub trait PacketsHost {
    /// Sends a message, already written. `Outgoing::LookTo.send((4, 7))` is easier.
    #[needs(Packets)]
    fn send(&mut self, name: Outgoing, body: &[u8]);

    /// Stops a message while the plugin runs. `Incoming::PromoArticles.block()` does the same.
    #[needs(Packets)]
    #[while_drawing]
    fn block(&mut self, name: PacketName);

    /// Lets it through again.
    #[needs(Packets)]
    #[while_drawing]
    fn unblock(&mut self, name: PacketName);
}
