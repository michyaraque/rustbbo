mod choices;
mod reader;
mod spots;
mod texts;

pub use self::choices::{Author, Clickable, Read, ReadText, Said, Words};
pub use self::reader::Reader;
pub use self::spots::{Clicked, Surface};
pub use self::texts::{MarkedText, letting_read, marked_texts, reading_of};
