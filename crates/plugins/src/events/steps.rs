use std::cell::RefCell;
use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::{Message, UserMoved};
use crate::objects::{Tile, User};
use crate::wire;

/// What several users do at once. Each one is told whole only when they are not as the plugin already knows them.
#[doc(hidden)]
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Steps {
    /// The users that were told before are no longer of any use.
    pub is_first: bool,
    pub users: Vec<User>,
    pub steps: Vec<Step>,
}

#[doc(hidden)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Step {
    /// The number of the user in the room.
    pub index: i32,
    pub from: Tile,
    pub to: Tile,
    pub is_walking: bool,
}

thread_local! {
    static KNOWN: RefCell<BTreeMap<i32, User>> = const { RefCell::new(BTreeMap::new()) };
}

impl From<&UserMoved> for Step {
    fn from(moved: &UserMoved) -> Self {
        Self { index: moved.user.index, from: moved.from, to: moved.to, is_walking: moved.is_walking }
    }
}

impl Message for UserMoved {
    type Carried = Steps;

    fn pack(&self) -> Vec<u8> {
        wire::encode(&Steps { is_first: false, users: vec![self.user.clone()], steps: vec![self.into()] })
    }

    fn each(bytes: &[u8], mut hear: impl FnMut(&mut Self)) {
        let Some(Steps { is_first, users, steps }) = wire::decode(bytes) else { return };
        KNOWN.with_borrow_mut(|known| {
            if is_first {
                known.clear();
            }
            known.extend(users.into_iter().map(|user| (user.index, user)));
        });
        for Step { index, from, to, is_walking } in steps {
            let Some(user) = KNOWN.with_borrow_mut(|known| known.get_mut(&index).map(std::mem::take)) else { continue };
            let mut moved = Self { user, from, to, is_walking };
            hear(&mut moved);
            KNOWN.with_borrow_mut(|known| known.insert(index, moved.user));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn step(index: i32, x: i32) -> Step {
        Step { index, from: Tile { x, y: 0 }, to: Tile { x: x + 1, y: 0 }, is_walking: true }
    }

    fn heard(steps: &Steps) -> Vec<(String, i32)> {
        let mut heard = Vec::new();
        UserMoved::each(&wire::encode(steps), |moved| heard.push((moved.user.name.clone(), moved.to.x)));
        heard
    }

    #[test]
    fn who_was_told_before_does_not_travel_again() {
        let user = |index, name: &str| User { index, name: name.into(), ..User::default() };
        let first = Steps { is_first: true, users: vec![user(1, "Pip"), user(2, "Leo")], steps: vec![step(1, 0), step(2, 5), step(1, 1)] };
        assert_eq!(heard(&first), [("Pip".to_owned(), 1), ("Leo".to_owned(), 6), ("Pip".to_owned(), 2)]);
        assert_eq!(heard(&Steps { steps: vec![step(2, 6)], ..Steps::default() }), [("Leo".to_owned(), 7)]);
        assert_eq!(heard(&Steps { is_first: true, steps: vec![step(2, 7)], ..Steps::default() }), []);
    }
}
