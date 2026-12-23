use std::sync::LazyLock;
use std::sync::atomic::{AtomicU64, Ordering};

const SEATS: usize = 64;
const FIELDS: usize = 32;

static NAMES: LazyLock<Vec<String>> = LazyLock::new(|| (0..SEATS * FIELDS).map(|number| format!("field_{number}")).collect());
static TAKEN: AtomicU64 = AtomicU64::new(0);

/// The names a board can give to the fields that are being written, which no other board has meanwhile.
#[derive(Debug)]
pub struct Seat(Option<usize>);

impl Seat {
    pub fn take() -> Self {
        let taken = TAKEN.try_update(Ordering::Relaxed, Ordering::Relaxed, |taken| (taken != u64::MAX).then(|| taken | (taken + 1)));
        Self(taken.ok().map(|taken| taken.trailing_ones() as usize))
    }

    pub fn field(&self, index: usize) -> Option<&'static str> {
        let seat = self.0.filter(|_| index < FIELDS)?;
        NAMES.get(seat * FIELDS + index).map(String::as_str)
    }

    pub fn index(&self, field: &str) -> Option<usize> {
        (0..FIELDS).find(|&index| self.field(index) == Some(field))
    }
}

impl Drop for Seat {
    fn drop(&mut self) {
        if let Some(seat) = self.0 {
            TAKEN.fetch_and(!(1 << seat), Ordering::Relaxed);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn two_boards_never_share_a_field() {
        let (one, two) = (Seat::take(), Seat::take());
        assert_ne!(one.field(0), two.field(0));
        assert_eq!((one.field(FIELDS), one.index(two.field(3).expect("a name"))), (None, None));
        assert_eq!(two.index(two.field(3).expect("a name")), Some(3));
    }
}
