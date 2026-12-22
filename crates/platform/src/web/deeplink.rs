use std::io;

use crate::exchange::LinkHandler;

pub struct Mailbox;

impl Mailbox {
    pub fn open(_name: &str) -> io::Result<Self> {
        Err(io::ErrorKind::Unsupported.into())
    }

    pub fn take(&self) -> Option<String> {
        None
    }
}

pub fn deliver(_name: &str, _link: &str) -> bool {
    false
}

pub fn is_supported() -> bool {
    false
}

pub fn is_claimed(_handler: LinkHandler) -> bool {
    false
}

pub fn claim(_handler: LinkHandler) -> io::Result<()> {
    Err(io::ErrorKind::Unsupported.into())
}

pub fn release(_handler: LinkHandler) -> io::Result<()> {
    Err(io::ErrorKind::Unsupported.into())
}
