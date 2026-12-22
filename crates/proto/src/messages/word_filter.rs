use crate::messages::Outgoing;
use crate::wire::{Reader, WireResult, Writer};

pub fn parse_filtered_words(r: &mut Reader) -> WireResult<Vec<String>> {
    (0..r.int()?.max(0)).map(|_| r.string()).collect()
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WordFilterChange {
    Added(String),
    Removed(String),
    Refused,
}

impl WordFilterChange {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        let (result, word) = (r.int()?, r.string()?);
        Ok(match result {
            1 => Self::Added(word),
            3 => Self::Removed(word),
            _ => Self::Refused,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GetFilteredWords;

impl Outgoing for GetFilteredWords {
    const NAME: &'static str = "GetCustomFilter";
    fn write(&self, _: &mut Writer) {}
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AddFilteredWord(pub String);

impl Outgoing for AddFilteredWord {
    const NAME: &'static str = "AddToCustomFilter";
    fn write(&self, w: &mut Writer) {
        w.str(&self.0);
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RemoveFilteredWord(pub String);

impl Outgoing for RemoveFilteredWord {
    const NAME: &'static str = "RemoveFromCustomFilter";
    fn write(&self, w: &mut Writer) {
        w.str(&self.0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn body(write: impl FnOnce(&mut Writer)) -> Vec<u8> {
        let mut out = Vec::new();
        let mut w = Writer::begin(&mut out, 0);
        write(&mut w);
        w.finish();
        out.split_off(6)
    }

    #[test]
    fn words_and_changes_are_read() {
        let words = body(|w| {
            w.int(2).str("one").str("two");
        });
        assert_eq!(parse_filtered_words(&mut Reader::new(&words)).unwrap(), ["one", "two"]);
        for (result, expected) in
            [(0, WordFilterChange::Refused), (1, WordFilterChange::Added("one".into())), (3, WordFilterChange::Removed("one".into()))]
        {
            let change = body(|w| {
                w.int(result).str("one");
            });
            assert_eq!(WordFilterChange::parse(&mut Reader::new(&change)).unwrap(), expected);
        }
    }
}
