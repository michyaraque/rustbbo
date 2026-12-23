use std::borrow::Cow;

pub const MAX_MESSAGE_LENGTH: usize = 256 * 1024;

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum WireError {
    #[error("message ended early: wanted {wanted} bytes at {at}, {left} left")]
    Eof { at: usize, wanted: usize, left: usize },
    #[error("invalid message length {0}")]
    BadLength(i64),
    #[error("unsupported value {0}")]
    Unsupported(i32),
}

pub type WireResult<T> = Result<T, WireError>;

#[derive(Clone)]
pub struct Reader<'a> {
    buf: &'a [u8],
    pos: usize,
}

impl<'a> Reader<'a> {
    pub fn new(buf: &'a [u8]) -> Self {
        Self { buf, pos: 0 }
    }

    #[inline]
    pub fn remaining(&self) -> usize {
        self.buf.len() - self.pos
    }

    #[inline]
    pub fn position(&self) -> usize {
        self.pos
    }

    #[inline]
    fn take(&mut self, n: usize) -> WireResult<&'a [u8]> {
        if self.remaining() < n {
            return Err(WireError::Eof { at: self.pos, wanted: n, left: self.remaining() });
        }
        let s = &self.buf[self.pos..self.pos + n];
        self.pos += n;
        Ok(s)
    }

    #[inline]
    fn array<const N: usize>(&mut self) -> WireResult<[u8; N]> {
        Ok(self.take(N)?.try_into().unwrap())
    }

    pub fn int(&mut self) -> WireResult<i32> {
        Ok(i32::from_be_bytes(self.array()?))
    }
    pub fn uint(&mut self) -> WireResult<u32> {
        Ok(u32::from_be_bytes(self.array()?))
    }
    pub fn short(&mut self) -> WireResult<i16> {
        Ok(i16::from_be_bytes(self.array()?))
    }
    pub fn ushort(&mut self) -> WireResult<u16> {
        Ok(u16::from_be_bytes(self.array()?))
    }
    pub fn byte(&mut self) -> WireResult<i8> {
        Ok(self.array::<1>()?[0] as i8)
    }
    pub fn bool(&mut self) -> WireResult<bool> {
        let value = self.buf.get(self.pos).is_some_and(|&b| b != 0);
        self.pos = (self.pos + 1).min(self.buf.len());
        Ok(value)
    }
    pub fn float(&mut self) -> WireResult<f32> {
        Ok(f32::from_be_bytes(self.array()?))
    }
    pub fn double(&mut self) -> WireResult<f64> {
        Ok(f64::from_be_bytes(self.array()?))
    }
    pub fn long(&mut self) -> WireResult<i64> {
        Ok(i64::from_be_bytes(self.array()?))
    }

    pub fn str(&mut self) -> WireResult<Cow<'a, str>> {
        let len = (self.ushort()? as usize).min(self.remaining());
        let bytes = self.take(len)?;
        Ok(String::from_utf8_lossy(bytes))
    }

    pub fn string(&mut self) -> WireResult<String> {
        self.str().map(Cow::into_owned)
    }

    pub fn bytes(&mut self, n: usize) -> WireResult<&'a [u8]> {
        self.take(n)
    }

    pub fn rest(&mut self) -> &'a [u8] {
        let s = &self.buf[self.pos..];
        self.pos = self.buf.len();
        s
    }
}

pub struct Writer<'a> {
    out: &'a mut Vec<u8>,
    start: usize,
}

impl<'a> Writer<'a> {
    pub fn begin(out: &'a mut Vec<u8>, id: u16) -> Self {
        let start = out.len();
        out.extend_from_slice(&[0, 0, 0, 0]);
        out.extend_from_slice(&id.to_be_bytes());
        Self { out, start }
    }

    pub fn int(&mut self, v: i32) -> &mut Self {
        self.out.extend_from_slice(&v.to_be_bytes());
        self
    }
    pub fn short(&mut self, v: i16) -> &mut Self {
        self.out.extend_from_slice(&v.to_be_bytes());
        self
    }
    pub fn byte(&mut self, v: i8) -> &mut Self {
        self.out.push(v as u8);
        self
    }
    pub fn bool(&mut self, v: bool) -> &mut Self {
        self.out.push(v as u8);
        self
    }
    pub fn float(&mut self, v: f32) -> &mut Self {
        self.out.extend_from_slice(&v.to_be_bytes());
        self
    }
    pub fn double(&mut self, v: f64) -> &mut Self {
        self.out.extend_from_slice(&v.to_be_bytes());
        self
    }
    pub fn long(&mut self, v: i64) -> &mut Self {
        self.out.extend_from_slice(&v.to_be_bytes());
        self
    }
    pub fn str(&mut self, v: &str) -> &mut Self {
        let mut end = v.len().min(u16::MAX as usize);
        while !v.is_char_boundary(end) {
            end -= 1;
        }
        self.out.extend_from_slice(&(end as u16).to_be_bytes());
        self.out.extend_from_slice(&v.as_bytes()[..end]);
        self
    }
    pub fn blob(&mut self, v: &[u8]) -> &mut Self {
        self.int(v.len() as i32);
        self.out.extend_from_slice(v);
        self
    }

    pub fn raw(&mut self, v: &[u8]) {
        self.out.extend_from_slice(v);
    }

    pub fn finish(self) -> std::ops::Range<usize> {
        let len = (self.out.len() - self.start - 4) as i32;
        self.out[self.start..self.start + 4].copy_from_slice(&len.to_be_bytes());
        self.start..self.out.len()
    }
}

#[derive(Debug, Clone)]
pub struct Frame {
    pub id: u16,
    pub body: bytes::Bytes,
}

impl Frame {
    pub fn reader(&self) -> Reader<'_> {
        Reader::new(&self.body)
    }
}

#[derive(Default)]
pub struct Deframer {
    buf: bytes::BytesMut,
}

impl Deframer {
    pub fn push(&mut self, data: &[u8]) {
        self.buf.extend_from_slice(data);
    }

    pub fn next_frame(&mut self) -> WireResult<Option<Frame>> {
        if self.buf.len() < 6 {
            return Ok(None);
        }
        let len = i32::from_be_bytes(self.buf[..4].try_into().unwrap());
        if len < 2 || len as usize > MAX_MESSAGE_LENGTH {
            return Err(WireError::BadLength(len as i64));
        }
        let len = len as usize;
        if self.buf.len() < 4 + len {
            return Ok(None);
        }
        let mut frame = self.buf.split_to(4 + len);
        let _ = frame.split_to(4);
        let id = u16::from_be_bytes([frame[0], frame[1]]);
        let _ = frame.split_to(2);
        if self.buf.is_empty() && self.buf.capacity() > 64 * 1024 {
            self.buf = bytes::BytesMut::new();
        }
        Ok(Some(Frame { id, body: frame.freeze() }))
    }

    pub fn pending_mut(&mut self) -> &mut bytes::BytesMut {
        &mut self.buf
    }
}

#[cfg(test)]
mod tests {

    #[test]
    fn strings_and_bools_past_the_end_are_clamped_like_the_reference() {
        let data = [0xFF, 0xFF, b'a', b'b'];
        let mut r = Reader::new(&data);
        assert_eq!(r.str().unwrap(), "ab");
        assert!(!r.bool().unwrap());
        assert!(r.int().is_err());
        assert!(Reader::new(&[0x00]).str().is_err());
    }

    use super::*;

    #[test]
    fn roundtrip() {
        let mut out = Vec::new();
        let mut w = Writer::begin(&mut out, 4000);
        w.int(-5).str("héllo").bool(true).short(7).long(-2);
        let r = w.finish();
        assert_eq!(r, 0..out.len());

        let mut d = Deframer::default();
        d.push(&out[..3]);
        assert!(d.next_frame().unwrap().is_none());
        d.push(&out[3..]);
        let f = d.next_frame().unwrap().unwrap();
        assert_eq!(f.id, 4000);
        let mut rd = f.reader();
        assert_eq!(rd.int().unwrap(), -5);
        assert_eq!(rd.str().unwrap(), "héllo");
        assert!(rd.bool().unwrap());
        assert_eq!(rd.short().unwrap(), 7);
        assert_eq!(rd.long().unwrap(), -2);
        assert_eq!(rd.remaining(), 0);
        assert!(d.next_frame().unwrap().is_none());
    }

    #[test]
    fn rejects_bad_length() {
        let mut d = Deframer::default();
        d.push(&[0, 0, 0, 1, 0, 0]);
        assert!(d.next_frame().is_err());
    }
}
