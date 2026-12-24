use std::hash::Hash;
use std::ops::Range;
use std::rc::Rc;

use ahash::AHashMap;
use plugins::events::{TextPlace, WordLook};

use super::spots::Spots;

const MOST_KNOWN: usize = 512;

#[derive(Debug, Clone, Default, PartialEq, Eq, Hash)]
pub struct Author {
    pub name: String,
    pub id: Option<i32>,
    pub is_mine: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Said {
    pub place: TextPlace,
    pub author: Author,
    pub text: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Clickable {
    pub range: Range<usize>,
    pub look: WordLook,
    pub color: Option<u32>,
    pub tip: String,
    pub plugin: Rc<str>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Read {
    pub said: Rc<Said>,
    pub clickable: Vec<Clickable>,
}

#[derive(Debug, Default)]
pub struct Words {
    is_wanted: bool,
    round: u32,
    hasher: ahash::RandomState,
    asked: Vec<(u64, Rc<Said>)>,
    known: AHashMap<u64, Rc<Read>>,
    pub spots: Spots,
}

impl Words {
    pub fn want(&mut self, is_wanted: bool) {
        self.is_wanted = is_wanted;
        self.renew();
    }

    pub fn is_wanted(&self) -> bool {
        self.is_wanted
    }

    pub fn renew(&mut self) {
        self.round = self.round.wrapping_add(1);
        self.asked.clear();
        self.known.clear();
    }

    pub fn take_asked(&mut self) -> Vec<Rc<Said>> {
        std::mem::take(&mut self.asked).into_iter().map(|(_, said)| said).collect()
    }

    pub fn answer(&mut self, said: Rc<Said>, clickable: Vec<Clickable>) {
        if self.known.len() >= MOST_KNOWN {
            self.known.clear();
        }
        self.known.insert(self.key(&said), Rc::new(Read { said, clickable }));
    }

    fn key(&self, said: impl Hash) -> u64 {
        self.hasher.hash_one(said)
    }

    pub fn find(&mut self, place: TextPlace, author: &Author, text: &str) -> Option<Rc<Read>> {
        if !self.is_wanted || text.is_empty() {
            return None;
        }
        let key = self.key((place, author, text));
        if let Some(read) = self.known.get(&key) {
            return Some(Rc::clone(read));
        }
        if self.asked.iter().all(|(asked, _)| *asked != key) {
            self.asked.push((key, Rc::new(Said { place, author: author.clone(), text: text.to_owned() })));
        }
        None
    }
}

#[derive(Debug, Clone, Default)]
pub struct ReadText {
    round: Option<u32>,
    waiting: Option<Rc<Said>>,
    read: Option<Rc<Read>>,
}

impl ReadText {
    pub fn is_unasked(&self, words: &Words) -> bool {
        words.is_wanted && self.round != Some(words.round)
    }

    pub fn ask(&mut self, words: &Words, said: Said) {
        self.round = Some(words.round);
        self.waiting = Some(Rc::new(said)).filter(|said| !said.text.is_empty());
    }

    pub fn follow(&mut self, words: &mut Words) {
        if !words.is_wanted {
            return self.forget();
        }
        let Some(Said { place, author, text }) = self.waiting.as_deref() else { return };
        if let Some(read) = words.find(*place, author, text) {
            self.waiting = None;
            self.read = Some(read).filter(|read| !read.clickable.is_empty());
        }
    }

    pub fn forget(&mut self) {
        *self = Self::default();
    }

    pub fn read(&self) -> Option<&Rc<Read>> {
        self.read.as_ref()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn choice(range: Range<usize>) -> Clickable {
        Clickable { range, look: WordLook::Plain, color: None, tip: String::new(), plugin: "tools".into() }
    }

    fn said() -> Said {
        Said { place: TextPlace::Bubble, author: Author::default(), text: "say :sit".into() }
    }

    #[test]
    fn a_text_is_asked_once_until_the_choices_are_renewed() {
        let (mut words, mut text) = (Words::default(), ReadText::default());
        let follow = |text: &mut ReadText, words: &mut Words| {
            if text.is_unasked(words) {
                text.ask(words, said());
            }
            text.follow(words);
        };
        follow(&mut text, &mut words);
        assert!(words.take_asked().is_empty(), "no plugin wants the texts");
        words.want(true);
        follow(&mut text, &mut words);
        follow(&mut text, &mut words);
        let mut asked = words.take_asked();
        assert_eq!(asked.iter().map(|asked| &*asked.text).collect::<Vec<_>>(), ["say :sit"]);
        words.answer(asked.remove(0), vec![choice(4..8)]);
        follow(&mut text, &mut words);
        assert_eq!((text.read().map(|read| read.clickable.len()), words.take_asked().len()), (Some(1), 0));
        words.renew();
        follow(&mut text, &mut words);
        assert_eq!((text.read().is_some(), words.take_asked().len()), (true, 1));
        words.want(false);
        follow(&mut text, &mut words);
        assert!(text.read().is_none());
    }
}
