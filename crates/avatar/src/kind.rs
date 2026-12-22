use std::fmt;

pub const MAX_NAME: usize = 8;

#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Default)]
pub struct PartKind([u8; MAX_NAME]);

impl PartKind {
    pub fn new(name: &str) -> Option<Self> {
        let bytes = name.as_bytes();
        if bytes.is_empty() || bytes.len() > MAX_NAME || !bytes.iter().all(u8::is_ascii_graphic) {
            return None;
        }
        let mut tag = [0u8; MAX_NAME];
        tag[..bytes.len()].copy_from_slice(bytes);
        Some(Self(tag))
    }

    pub const fn from_bytes(tag: [u8; MAX_NAME]) -> Self {
        Self(tag)
    }

    pub fn as_str(&self) -> &str {
        let len = self.0.iter().position(|&b| b == 0).unwrap_or(MAX_NAME);
        std::str::from_utf8(&self.0[..len]).unwrap_or_default()
    }
}

impl fmt::Debug for PartKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl fmt::Display for PartKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

#[macro_export]
macro_rules! kind {
    ($s:literal) => {{
        const fn tag(s: &str) -> [u8; $crate::kind::MAX_NAME] {
            let b = s.as_bytes();
            let mut t = [0u8; $crate::kind::MAX_NAME];
            let mut i = 0;
            while i < b.len() {
                t[i] = b[i];
                i += 1;
            }
            t
        }
        $crate::kind::PartKind::from_bytes(tag($s))
    }};
}
