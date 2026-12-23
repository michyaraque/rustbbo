use crate::market::{MarketSearch, SaleState};

/// The marketplace, where players sell to each other. A plugin can look but never buy nor sell.
#[plugin_macros::calls(Market)]
pub trait MarketHost {
    /// Looks for offers: `Market.ask(&MarketSearch::named("throne"))`. They arrive in the event `market_found`.
    #[needs(Shop)]
    #[while_drawing]
    fn ask(&mut self, search: &MarketSearch);

    /// Asks for the prices of a furni, by its class or its name. They arrive in the event `market_prices`.
    #[needs(Shop)]
    #[while_drawing]
    fn ask_prices(&mut self, furni: &str);

    /// Asks for what you sell or have sold. It arrives in the event `market_sales`.
    #[needs(Shop)]
    #[while_drawing]
    fn ask_sales(&mut self, state: SaleState);
}
