use plugins::belongings::Currency;
use plugins::events::{Event, Payment};
use proto::wire::{Reader, WireResult};

use crate::host::State;
use crate::session::activity_points::{CREDITS, DIAMONDS, DUCKET, EMERALD, SILVER};

const SEASONAL: i32 = 101;

/// The number the hotel gives to a currency.
pub fn number(currency: Currency) -> i32 {
    match currency {
        Currency::Duckets => DUCKET,
        Currency::Diamonds => DIAMONDS,
        Currency::Silver => SILVER,
        Currency::Emeralds => EMERALD,
        Currency::SeasonalOne => SEASONAL,
        Currency::SeasonalTwo => SEASONAL + 1,
        Currency::SeasonalThree => SEASONAL + 2,
        Currency::SeasonalFour => SEASONAL + 3,
        Currency::SeasonalFive => SEASONAL + 4,
        _ => CREDITS,
    }
}

pub fn currency(kind: i32) -> Option<Currency> {
    Currency::ALL.iter().copied().find(|&currency| number(currency) == kind)
}

/// The money of the collectibles, which the client does not keep with the rest.
#[derive(Default)]
pub struct Purse {
    silver: i32,
    emeralds: i32,
    told: Told,
}

/// The currencies whose amount has already been said: the first time nobody has paid anything.
#[derive(Default)]
struct Told(Vec<Currency>);

impl Told {
    fn payment(&mut self, currency: Currency, before: i32, now: i32) -> Option<Payment> {
        let is_first = !self.0.contains(&currency);
        if is_first {
            self.0.push(currency);
        }
        (before != now && (before != 0 || !is_first)).then_some(Payment { currency, before, now })
    }
}

impl Purse {
    pub fn amount(&self, state: &State, currency: Currency) -> i32 {
        match currency {
            Currency::Credits => state.wallet.credits,
            Currency::Silver => self.silver,
            Currency::Emeralds => self.emeralds,
            other => state.wallet.points(number(other)),
        }
    }

    pub fn hear(&mut self, state: &State, name: &str, r: &mut Reader, happened: &mut Vec<Event>) -> WireResult<()> {
        let told = &mut self.told;
        let mut paid = |currency: Option<Currency>, before: i32, now: i32| {
            happened.extend(currency.and_then(|currency| told.payment(currency, before, now)).map(Event::from));
        };
        match name {
            "CreditBalance" => {
                let balance = r.str()?;
                let now = balance.split('.').next().and_then(|whole| whole.parse().ok()).unwrap_or(0);
                paid(Some(Currency::Credits), state.wallet.credits, now);
            }
            "ActivityPoints" => {
                for _ in 0..r.int()?.max(0) {
                    let (kind, now) = (r.int()?, r.int()?);
                    paid(currency(kind), state.wallet.points(kind), now);
                }
            }
            "ActivityPointNotification" => {
                let (now, _, kind) = (r.int()?, r.int()?, r.int()?);
                paid(currency(kind), state.wallet.points(kind), now);
            }
            "SilverBalance" => {
                let now = r.int()?;
                paid(Some(Currency::Silver), std::mem::replace(&mut self.silver, now), now);
            }
            "EmeraldBalance" => {
                let now = r.int()?;
                paid(Some(Currency::Emeralds), std::mem::replace(&mut self.emeralds, now), now);
            }
            _ => {}
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::session::activity_points::is_seasonal;

    #[test]
    fn the_first_balance_is_not_a_payment() {
        let mut told = Told::default();
        assert_eq!((told.payment(Currency::Credits, 0, 50), told.payment(Currency::Duckets, 0, 0)), (None, None));
        let earned = |currency, before, now| Some(Payment { currency, before, now });
        assert_eq!(told.payment(Currency::Credits, 50, 80), earned(Currency::Credits, 50, 80));
        assert_eq!(told.payment(Currency::Duckets, 0, 10), earned(Currency::Duckets, 0, 10));
        assert_eq!(told.payment(Currency::Silver, 5, 10), earned(Currency::Silver, 5, 10), "it was known before anybody listened");
    }

    #[test]
    fn every_currency_has_its_number() {
        for &one in Currency::ALL {
            assert_eq!(currency(number(one)), Some(one));
            assert_eq!(is_seasonal(number(one)), one.name().starts_with("Seasonal"));
        }
        assert_eq!(currency(12_345), None);
    }
}
