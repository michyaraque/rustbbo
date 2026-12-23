use ahash::AHashMap;
use plugins::events::{Step, Steps, UserMoved};
use plugins::objects::User;

const MOST_KNOWN: usize = 1_000;

/// The users a plugin already knows, so that a step of theirs does not tell again who they are.
#[derive(Default)]
pub struct Crowd {
    known: AHashMap<i32, User>,
}

impl Crowd {
    /// The next step tells again who everybody is: the numbers of the users are other ones in another room.
    pub fn forget(&mut self) {
        self.known.clear();
    }

    pub fn tell(&mut self, moves: &[UserMoved]) -> Steps {
        if self.known.len() > MOST_KNOWN {
            self.known.clear();
        }
        let is_first = self.known.is_empty();
        let mut users = Vec::new();
        for UserMoved { user, .. } in moves {
            if self.known.get(&user.index) != Some(user) {
                self.known.insert(user.index, user.clone());
                users.push(user.clone());
            }
        }
        Steps { is_first, users, steps: moves.iter().map(Step::from).collect() }
    }
}

#[cfg(test)]
mod tests {
    use plugins::objects::Tile;

    use super::*;

    #[test]
    fn a_user_is_told_again_only_when_something_of_them_changes() {
        let step = |motto: &str| {
            let user = User { index: 4, name: "Pip".into(), motto: motto.into(), ..User::default() };
            UserMoved { user, from: Tile { x: 1, y: 1 }, to: Tile { x: 2, y: 1 }, is_walking: true }
        };
        let mut crowd = Crowd::default();
        let mut told = |motto| {
            let steps = crowd.tell(&[step(motto), step(motto)]);
            (steps.is_first, steps.users.len(), steps.steps.len())
        };
        assert_eq!([told("a"), told("a"), told("b")], [(true, 1, 2), (false, 0, 2), (false, 1, 2)]);
        crowd.forget();
        assert!(crowd.tell(&[step("b")]).is_first);
    }
}
