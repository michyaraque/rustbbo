//! The fields of a message, one behind another.

/// Reads the fields of a message in order: `let index: i32 = fields.take()?;`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Fields {
    body: Vec<u8>,
    at: usize,
}

impl Fields {
    #[doc(hidden)]
    pub fn new(body: Vec<u8>) -> Self {
        Self { body, at: 0 }
    }

    /// The next field, or nothing when the message has no more.
    pub fn take<T: Read>(&mut self) -> Option<T> {
        T::read(self)
    }

    /// The bytes that have not been read yet.
    pub fn rest(&self) -> &[u8] {
        self.body.get(self.at..).unwrap_or_default()
    }

    fn cut(&mut self, length: usize) -> Option<&[u8]> {
        let end = self.at.checked_add(length)?;
        let bytes = self.body.get(self.at..end)?;
        self.at = end;
        Some(bytes)
    }
}

/// What can be read from a message: numbers, texts, yes or no, lists and several of them together.
pub trait Read: Sized {
    #[doc(hidden)]
    fn read(fields: &mut Fields) -> Option<Self>;
}

/// What can be written in a message.
pub trait Write {
    #[doc(hidden)]
    fn write(&self, body: &mut Vec<u8>);
}

#[doc(hidden)]
pub fn bytes_of(fields: &impl Write) -> Vec<u8> {
    let mut body = Vec::new();
    fields.write(&mut body);
    body
}

macro_rules! numbers {
    ($($number:ty),*) => {
        $(impl Read for $number {
            fn read(fields: &mut Fields) -> Option<Self> {
                fields.cut(size_of::<Self>())?.try_into().ok().map(Self::from_be_bytes)
            }
        }

        impl Write for $number {
            fn write(&self, body: &mut Vec<u8>) {
                body.extend_from_slice(&self.to_be_bytes());
            }
        })*
    };
}

numbers!(i8, i16, i32, i64, u8, u16, f32, f64);

impl Read for bool {
    fn read(fields: &mut Fields) -> Option<Self> {
        u8::read(fields).map(|byte| byte != 0)
    }
}

impl Write for bool {
    fn write(&self, body: &mut Vec<u8>) {
        body.push(u8::from(*self));
    }
}

impl Read for String {
    fn read(fields: &mut Fields) -> Option<Self> {
        let length = u16::read(fields)?;
        fields.cut(length.into()).map(|bytes| Self::from_utf8_lossy(bytes).into_owned())
    }
}

impl Write for str {
    fn write(&self, body: &mut Vec<u8>) {
        let length = self.floor_char_boundary(self.len().min(u16::MAX.into()));
        (length as u16).write(body);
        body.extend_from_slice(&self.as_bytes()[..length]);
    }
}

impl Write for String {
    fn write(&self, body: &mut Vec<u8>) {
        self.as_str().write(body);
    }
}

impl<T: Write + ?Sized> Write for &T {
    fn write(&self, body: &mut Vec<u8>) {
        (**self).write(body);
    }
}

/// A list: how many there are and each one.
impl<T: Read> Read for Vec<T> {
    fn read(fields: &mut Fields) -> Option<Self> {
        let count = usize::try_from(i32::read(fields)?).ok().filter(|count| *count <= fields.body.len())?;
        (0..count).map(|_| T::read(fields)).collect()
    }
}

impl<T: Write> Write for Vec<T> {
    fn write(&self, body: &mut Vec<u8>) {
        (self.len() as i32).write(body);
        self.iter().for_each(|one| one.write(body));
    }
}

macro_rules! together {
    ($($($field:ident)*;)*) => {
        $(#[allow(non_snake_case, unused_variables)]
        impl<$($field: Read),*> Read for ($($field,)*) {
            fn read(fields: &mut Fields) -> Option<Self> {
                Some(($($field::read(fields)?,)*))
            }
        }

        #[allow(non_snake_case, unused_variables)]
        impl<$($field: Write),*> Write for ($($field,)*) {
            fn write(&self, body: &mut Vec<u8>) {
                let ($($field,)*) = self;
                $($field.write(body);)*
            }
        })*
    };
}

together! {
    ;
    A;
    A B;
    A B C;
    A B C D;
    A B C D E;
    A B C D E F;
    A B C D E F G;
    A B C D E F G H;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_written_is_read_again() {
        let sent = (7, "hola", true, vec![1i16, 2], 2.5f64);
        let mut fields = Fields::new(bytes_of(&sent));
        assert_eq!(fields.take::<(i32, String)>(), Some((7, "hola".to_owned())));
        assert_eq!(fields.take::<(bool, Vec<i16>, f64)>(), Some((true, vec![1, 2], 2.5)));
        assert!(fields.rest().is_empty() && fields.take::<bool>().is_none());
    }

    #[test]
    fn a_message_that_lies_about_its_length_is_not_read() {
        assert_eq!(Fields::new(vec![0, 9, b'a']).take::<String>(), None);
        assert_eq!(Fields::new(vec![0x7f, 0xff, 0xff, 0xff]).take::<Vec<()>>(), None);
        assert_eq!(Fields::new(vec![0xff; 4]).take::<Vec<i32>>(), None);
    }
}
