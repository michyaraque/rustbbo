use avatar::compose::{Composer, Portrait, Scale};
use render::Quad;

use crate::host::State;
use crate::imaging::likeness::{Cut, Likeness};

pub const SOUTH_EAST: u8 = 2;
pub const SOUTH: u8 = 3;
pub const SOUTH_WEST: u8 = 4;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Who {
    Me,
    Nobody,
    Figure(String),
}

pub struct Seat {
    pub slot: Box<str>,
    pub who: Who,
    likeness: Likeness,
}

pub const fn body(dir: u8) -> Portrait {
    Portrait { scale: Scale::Large, dir, head_only: false }
}

pub const fn head(dir: u8) -> Portrait {
    Portrait { scale: Scale::Large, dir, head_only: true }
}

impl Seat {
    pub fn new(slot: Box<str>, who: Who, portrait: Portrait, cut: Cut) -> Self {
        Self { slot, who, likeness: Likeness::new(portrait, cut) }
    }

    pub fn show(&mut self, composer: &mut Composer, state: &mut State, me: &str) {
        match &self.who {
            Who::Me => self.likeness.show(composer, state, me),
            Who::Figure(figure) => self.likeness.show(composer, state, figure),
            Who::Nobody => {}
        }
    }

    pub fn bitmap(&self) -> Option<(&str, &[Quad])> {
        (self.who != Who::Nobody).then(|| (&*self.slot, self.likeness.quads()))
    }
}
