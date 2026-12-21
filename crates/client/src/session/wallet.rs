use assets::gamedata::Gamedata;
use proto::messages::NotEnoughBalance;

use super::activity_points;
use crate::host::{Alert, AlertKind, Event};

pub const DUCKETS: i32 = 0;
const CURRENCY_NAME: &str = "%currencyname%";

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

    pub fn points(&self, kind: i32) -> i32 {
        self.points.iter().find(|(k, _)| *k == kind).map_or(0, |(_, v)| *v)
    }

    pub fn missing_for(&self, credits: i32, points: i32, kind: i32) -> Option<NotEnoughBalance> {
        if credits > 0 && credits > self.credits {
            return Some(NotEnoughBalance { credits: true, points: false, points_type: None });
        }
        (points > 0 && points > self.points(kind)).then_some(NotEnoughBalance { credits: false, points: true, points_type: Some(kind) })
    }
}

fn alert(kind: AlertKind, title: impl Into<String>, summary: impl Into<String>) -> Event {
    Event::Alert(Alert { kind, title: title.into(), summary: summary.into() })
}

pub fn not_enough(gamedata: &Gamedata, balance: &NotEnoughBalance) -> Option<Event> {
    if balance.credits {
        return Some(alert(AlertKind::Confirm, "${catalog.alert.notenough.title}", "${catalog.alert.notenough.credits.description}"));
    }
    if !balance.points {
        return None;
    }
    let kind = balance.points_type.unwrap_or(DUCKETS);
    let name = activity_points::name(kind, gamedata);
    let text = |key: &str| gamedata.texts.get(key).unwrap_or_default().replace(CURRENCY_NAME, &name);
    let dialog = if kind == DUCKETS { AlertKind::Confirm } else { AlertKind::Alert };
    Some(alert(dialog, text("catalog.alert.notenough.activitypoints.title"), text("catalog.alert.notenough.activitypoints.description")))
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
    }

    #[test]
    fn missing_credits_are_reported_before_missing_points() {
        let mut wallet = Wallet { credits: 10, ..Wallet::default() };
        wallet.set_points(5, 3);
        assert_eq!(wallet.missing_for(10, 3, 5), None);
        assert_eq!(wallet.missing_for(0, 0, 5), None);
        assert!(wallet.missing_for(11, 9, 5).is_some_and(|b| b.credits));
        assert_eq!(wallet.missing_for(1, 4, 5).and_then(|b| b.points_type), Some(5));
    }
}
