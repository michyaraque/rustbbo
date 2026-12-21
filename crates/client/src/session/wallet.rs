use assets::gamedata::Gamedata;

use super::activity_points;
use crate::host::{Alert, AlertKind, Event};

pub const DUCKETS: i32 = 0;
const CURRENCY_NAME: &str = "%currencyname%";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Shortage {
    Credits,
    Points(i32),
}

impl Shortage {
    pub fn alert(self, gamedata: &Gamedata) -> Event {
        let (kind, title, summary) = match self {
            Self::Credits => {
                (AlertKind::Confirm, "${catalog.alert.notenough.title}".into(), "${catalog.alert.notenough.credits.description}".into())
            }
            Self::Points(points) => {
                let name = activity_points::name(points, gamedata);
                let text = |key: &str| gamedata.texts.get(key).unwrap_or_default().replace(CURRENCY_NAME, &name);
                let kind = if points == DUCKETS { AlertKind::Confirm } else { AlertKind::Alert };
                let part = |part: &str| text(&format!("catalog.alert.notenough.activitypoints.{part}"));
                (kind, part("title"), part("description"))
            }
        };
        Event::Alert(Alert { kind, title, summary })
    }
}

#[derive(Debug, Clone, Default)]
pub struct Wallet {
    pub credits: i32,
    points: Vec<(i32, i32)>,
}

impl Wallet {
    pub fn set_points(&mut self, kind: i32, amount: i32) {
        match self.points.iter_mut().find(|(k, _)| *k == kind) {
            Some(entry) => entry.1 = amount,
            None => self.points.push((kind, amount)),
        }
    }

    pub fn shortage(&self, credits: i32, duckets: i32) -> Option<Shortage> {
        if self.credits < credits {
            Some(Shortage::Credits)
        } else {
            (self.points(DUCKETS) < duckets).then_some(Shortage::Points(DUCKETS))
        }
    }

    pub fn points(&self, kind: i32) -> i32 {
        self.points.iter().find(|(k, _)| *k == kind).map_or(0, |(_, v)| *v)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn points_are_kept_per_type() {
        let mut wallet = Wallet::default();
        assert_eq!(wallet.points(DUCKETS), 0);
        wallet.set_points(DUCKETS, 40);
        wallet.set_points(5, 3);
        wallet.set_points(DUCKETS, 12);
        assert_eq!((wallet.points(DUCKETS), wallet.points(5)), (12, 3));
        wallet.credits = 2;
        assert_eq!(wallet.shortage(2, 12), None);
        assert_eq!(wallet.shortage(3, 13), Some(Shortage::Credits));
        assert_eq!(wallet.shortage(0, 13), Some(Shortage::Points(DUCKETS)));
    }
}
