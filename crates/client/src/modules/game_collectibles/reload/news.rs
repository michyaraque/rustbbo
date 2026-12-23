use ahash::AHashSet;

const KINDS: usize = 4;
const PATIENCE: f64 = 8.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Collectible,
    Avatar,
    Style,
    Reward,
}

type Owned = Option<AHashSet<String>>;

#[derive(Debug)]
struct Check {
    before: [Owned; KINDS],
    answered: [bool; KINDS],
    until: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    Arrived([usize; KINDS]),
    Nothing,
    Unknown,
}

#[derive(Debug, Default)]
pub struct News {
    owned: [Owned; KINDS],
    check: Option<Check>,
}

impl News {
    pub fn learn(&mut self, kind: Kind, owned: impl IntoIterator<Item = String>) {
        self.owned[kind as usize] = Some(owned.into_iter().collect());
        if let Some(check) = &mut self.check {
            check.answered[kind as usize] = true;
        }
    }

    pub fn start(&mut self, now: f64) {
        self.check = Some(Check { before: self.owned.clone(), answered: [false; KINDS], until: now + PATIENCE });
    }

    pub fn finish(&mut self, now: f64) -> Option<Outcome> {
        let check = self.check.take_if(|check| check.answered.iter().all(|answered| *answered) || now >= check.until)?;
        let mut arrived = [0; KINDS];
        let mut is_complete = true;
        for (kind, arrived) in arrived.iter_mut().enumerate() {
            match (&check.before[kind], &self.owned[kind]) {
                (Some(before), Some(after)) if check.answered[kind] => *arrived = after.difference(before).count(),
                _ => is_complete = false,
            }
        }
        Some(match arrived.iter().sum::<usize>() {
            0 if is_complete => Outcome::Nothing,
            0 => Outcome::Unknown,
            _ => Outcome::Arrived(arrived),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALL: [Kind; KINDS] = [Kind::Collectible, Kind::Avatar, Kind::Style, Kind::Reward];

    fn owned(ids: &[&str]) -> Vec<String> {
        ids.iter().map(|id| (*id).to_owned()).collect()
    }

    fn knowing(ids: &[&str]) -> News {
        let mut news = News::default();
        for kind in ALL {
            news.learn(kind, owned(ids));
        }
        news
    }

    #[test]
    fn what_was_not_there_before_is_new() {
        let mut news = knowing(&["a", "b"]);
        assert_eq!(news.finish(0.0), None);
        news.start(0.0);
        for kind in [Kind::Collectible, Kind::Style, Kind::Reward] {
            news.learn(kind, owned(&["b"]));
        }
        assert_eq!(news.finish(1.0), None);
        news.learn(Kind::Avatar, owned(&["a", "b", "c", "d"]));
        assert_eq!(news.finish(1.0), Some(Outcome::Arrived([0, 2, 0, 0])));
        assert_eq!(news.finish(1.0), None);
    }

    #[test]
    fn what_comes_without_reloading_is_not_told() {
        let mut news = knowing(&["a"]);
        for kind in ALL {
            news.learn(kind, owned(&["a", "b"]));
        }
        assert_eq!(news.finish(PATIENCE), None);
        news.start(10.0);
        for kind in ALL {
            news.learn(kind, owned(&["a", "b", "c"]));
        }
        assert_eq!(news.finish(11.0), Some(Outcome::Arrived([1, 1, 1, 1])));
    }

    #[test]
    fn nothing_new_is_only_said_when_everything_was_compared() {
        let mut news = knowing(&["a"]);
        news.start(0.0);
        for kind in ALL {
            news.learn(kind, owned(&["a"]));
        }
        assert_eq!(news.finish(1.0), Some(Outcome::Nothing));
        news.start(2.0);
        news.learn(Kind::Avatar, owned(&["a"]));
        assert_eq!((news.finish(3.0), news.finish(2.0 + PATIENCE)), (None, Some(Outcome::Unknown)));
        let mut unseen = News::default();
        unseen.start(0.0);
        for kind in ALL {
            unseen.learn(kind, owned(&["a"]));
        }
        assert_eq!(unseen.finish(1.0), Some(Outcome::Unknown));
    }
}
