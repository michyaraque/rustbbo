use crate::belongings::Currency;

/// Your money. A plugin can see it but never spend it.
#[plugin_macros::calls(Purse)]
pub trait PurseHost {
    /// How much you have of a currency. `Currency::Diamonds.amount()` does the same.
    #[needs(Purse)]
    fn amount(&mut self, currency: Currency) -> i32;

    /// Your credits.
    #[needs(Purse)]
    fn credits(&mut self) -> i32;

    /// The name the hotel gives to a currency, in its language.
    fn name_of(&mut self, currency: Currency) -> String;
}
