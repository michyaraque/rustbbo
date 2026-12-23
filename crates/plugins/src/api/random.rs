use std::ops::RangeInclusive;

/// Chance.
#[plugin_macros::calls(Random)]
pub trait RandomHost {
    /// Any number at all. `Random.number(1..=6)` is easier.
    fn bits(&mut self) -> u64;
}

impl Random {
    /// A number between two others, both included: `Random.number(1..=6)`.
    pub fn number(&self, range: RangeInclusive<i32>) -> i32 {
        let (least, most) = (i64::from(*range.start()), i64::from(*range.end()));
        let choices = (most - least + 1).max(1) as u64;
        (least + (self.bits() % choices) as i64) as i32
    }

    /// Whether something that happens this many times of every hundred happens now.
    pub fn chance(&self, percent: u8) -> bool {
        self.bits() % 100 < u64::from(percent)
    }

    /// One of a list, when it has any.
    pub fn pick<'a, T>(&self, list: &'a [T]) -> Option<&'a T> {
        let choices = u64::try_from(list.len()).ok().filter(|choices| *choices > 0)?;
        list.get((self.bits() % choices) as usize)
    }

    /// Mixes a list.
    pub fn shuffle<T>(&self, list: &mut [T]) {
        for last in (1..list.len()).rev() {
            list.swap(last, (self.bits() % (last as u64 + 1)) as usize);
        }
    }
}
