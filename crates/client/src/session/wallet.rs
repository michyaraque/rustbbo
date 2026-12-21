use assets::gamedata::{Gamedata, Variables};
use proto::messages::NotEnoughBalance;

use super::activity_points;
use crate::engine::browser;
use crate::host::{Alert, AlertKind, Event};

pub const DUCKETS: i32 = 0;
const CURRENCY_NAME: &str = "%currencyname%";
const SHOP_PAGE: &str = "web.shop.relativeUrl";
const SITE: &str = "url.prefix";

pub fn open_shop(variables: &Variables) {
    let url = browser::resolve(&variables.get(SITE).unwrap_or_default(), &variables.get(SHOP_PAGE).unwrap_or_default());
    if url.starts_with("http") {
        browser::open(&url);
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Shortage {
    Credits,
    Points(i32),
}

impl Shortage {
    pub fn reported(balance: &NotEnoughBalance) -> Option<Self> {
        if balance.credits {
            return Some(Self::Credits);
        }
        balance.points.then(|| Self::Points(balance.points_type.unwrap_or(DUCKETS)))
    }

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

    pub fn points(&self, kind: i32) -> i32 {
        self.points.iter().find(|(k, _)| *k == kind).map_or(0, |(_, v)| *v)
    }

    pub fn shortage(&self, credits: i32, points: i32, kind: i32) -> Option<Shortage> {
        if credits > 0 && credits > self.credits {
            return Some(Shortage::Credits);
        }
        (points > 0 && points > self.points(kind)).then_some(Shortage::Points(kind))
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
    }

    #[test]
    fn missing_credits_are_reported_before_missing_points() {
        let mut wallet = Wallet { credits: 10, ..Wallet::default() };
        wallet.set_points(5, 3);
        assert_eq!((wallet.shortage(10, 3, 5), wallet.shortage(0, 0, 5)), (None, None));
        assert_eq!(wallet.shortage(11, 9, 5), Some(Shortage::Credits));
        assert_eq!(wallet.shortage(1, 4, 5), Some(Shortage::Points(5)));
    }

    #[test]
    fn the_server_report_names_the_missing_currency() {
        let report = |credits, points, points_type| Shortage::reported(&NotEnoughBalance { credits, points, points_type });
        assert_eq!(report(true, true, Some(5)), Some(Shortage::Credits));
        assert_eq!(report(false, true, None), Some(Shortage::Points(DUCKETS)));
        assert_eq!(report(false, false, Some(5)), None);
    }
}
