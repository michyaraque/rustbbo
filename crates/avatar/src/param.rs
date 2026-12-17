use std::fmt;

const CAPACITY: usize = 23;

#[derive(Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct Param {
    len: u8,
    bytes: [u8; CAPACITY],
}

impl Param {
    pub fn new(value: &str) -> Self {
        let mut end = value.len().min(CAPACITY);
        while !value.is_char_boundary(end) {
            end -= 1;
        }
        let mut bytes = [0u8; CAPACITY];
        bytes[..end].copy_from_slice(&value.as_bytes()[..end]);
        Self { len: end as u8, bytes }
    }

    pub fn number(value: u32) -> Self {
        let mut buf = [0u8; 10];
        let mut n = value;
        let mut i = buf.len();
        loop {
            i -= 1;
            buf[i] = b'0' + (n % 10) as u8;
            n /= 10;
            if n == 0 {
                break;
            }
        }
        Self::new(std::str::from_utf8(&buf[i..]).unwrap_or_default())
    }

    pub fn as_str(&self) -> &str {
        std::str::from_utf8(&self.bytes[..self.len as usize]).unwrap_or_default()
    }

    pub fn is_empty(&self) -> bool {
        self.len == 0
    }
}

impl fmt::Debug for Param {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:?}", self.as_str())
    }
}

impl fmt::Display for Param {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stores_short_strings_inline() {
        assert_eq!(Param::number(1207).as_str(), "1207");
        assert_eq!(Param::number(0).as_str(), "0");
        assert_eq!(Param::new("fx5_1").as_str(), "fx5_1");
        assert!(Param::default().is_empty());
    }
}
