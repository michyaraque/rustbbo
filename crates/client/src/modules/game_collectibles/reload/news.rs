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
    arrived: [usize; KINDS],
}

impl News {
    pub fn learn(&mut self, kind: Kind, owned: impl IntoIterator<Item = String>) {
        let owned: AHashSet<String> = owned.into_iter().collect();
        let before = self.owned[kind as usize].replace(owned);
        match &mut self.check {
            Some(check) => check.answered[kind as usize] = true,
            None => {
                let after = self.owned[kind as usize].as_ref();
                self.arrived[kind as usize] += before.zip(after).map_or(0, |(before, after)| after.difference(&before).count());
            }
        }
    }

    pub fn arrive(&mut self, kind: Kind, amount: usize) {
        if self.check.is_none() {
            self.arrived[kind as usize] += amount;
        }
    }

    pub fn start(&mut self, now: f64) {
        self.check = Some(Check { before: self.owned.clone(), answered: [false; KINDS], until: now + PATIENCE });
    }

    pub fn finish(&mut self, now: f64) -> Option<Outcome> {
        if self.check.is_none() && self.arrived != [0; KINDS] {
            return Some(Outcome::Arrived(std::mem::take(&mut self.arrived)));
        }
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
    fn what_comes_without_asking_is_told_too() {
        let mut news = knowing(&["a"]);
        assert_eq!(news.finish(0.0), None);
        news.learn(Kind::Style, owned(&["a", "b"]));
        news.arrive(Kind::Collectible, 2);
        assert_eq!((news.finish(0.0), news.finish(0.0)), (Some(Outcome::Arrived([2, 0, 1, 0])), None));
        news.start(1.0);
        news.arrive(Kind::Collectible, 1);
        assert_eq!((news.finish(1.0), news.finish(1.0 + PATIENCE), news.finish(2.0 + PATIENCE)), (None, Some(Outcome::Unknown), None));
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
