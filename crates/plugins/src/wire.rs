use serde::Serialize;
use serde::de::DeserializeOwned;

/// Goes over the types that travel, for the test that keeps their format.
#[doc(hidden)]
pub trait Shapes {
    fn shape<T: DeserializeOwned>(&mut self, name: &str);
}

/// Panics only when a message of this crate cannot be written, which is an error of this crate.
pub fn encode<T: Serialize + ?Sized>(value: &T) -> Vec<u8> {
    postcard::to_allocvec(value).expect("every message can be written")
}

pub fn decode<T: DeserializeOwned>(bytes: &[u8]) -> Option<T> {
    postcard::from_bytes(bytes).ok()
}
