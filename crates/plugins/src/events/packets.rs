use serde::{Deserialize, Serialize};

use crate::packets::{Fields, Incoming, Outgoing, Read, Write};

/// A message that arrives from the hotel, before the client hears it.
#[plugin_macros::cancellable]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PacketIn {
    /// Which one it is.
    pub name: Incoming,
    /// Its fields as they travel.
    pub body: Vec<u8>,
}

/// A message that the client is about to send to the hotel.
#[plugin_macros::cancellable]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PacketOut {
    /// Which one it is.
    pub name: Outgoing,
    /// Its fields as they travel.
    pub body: Vec<u8>,
}

macro_rules! packet {
    ($($packet:ident),*) => {
        $(impl $packet {
            /// Its fields, to read them one by one.
            pub fn fields(&self) -> Fields {
                Fields::new(self.body.clone())
            }

            /// Its first fields: `packet.read::<(i32, String)>()`.
            pub fn read<T: Read>(&self) -> Option<T> {
                self.fields().take()
            }

            /// Changes its first fields and leaves the rest as it is. `packet.change((index, "hello".to_owned()))`
            pub fn change<T: Read + Write>(&mut self, first: T) {
                let mut fields = self.fields();
                if fields.take::<T>().is_some() {
                    let mut body = Vec::with_capacity(self.body.len());
                    first.write(&mut body);
                    body.extend_from_slice(fields.rest());
                    self.body = body;
                }
            }

            /// Writes all of its fields again.
            pub fn write(&mut self, fields: impl Write) {
                self.body.clear();
                fields.write(&mut self.body);
            }
        })*
    };
}

packet!(PacketIn, PacketOut);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn changing_the_first_fields_leaves_the_rest() {
        let mut packet = PacketIn::new(Incoming::Chat, Vec::new());
        packet.write((7, "hola", 3, true));
        packet.change((8, "adios".to_owned()));
        assert_eq!(packet.read(), Some((8, "adios".to_owned(), 3, true)));
        let before = packet.clone();
        packet.change((1i64, 1i64, 1i64, 1i64));
        assert_eq!(packet, before);
    }
}
