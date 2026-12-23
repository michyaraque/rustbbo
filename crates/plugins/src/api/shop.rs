/// The shop. A plugin can look and open the window that asks whether to buy, but only the player can accept it.
#[plugin_macros::calls(Shop)]
pub trait ShopHost {
    /// Asks for every page of the shop. They arrive in the event `shop_pages`.
    #[needs(Shop)]
    #[while_drawing]
    fn ask_pages(&mut self);

    /// Asks for what a page sells. It arrives in the event `shop_offers`. `page.ask_offers()` does the same.
    #[needs(Shop)]
    #[while_drawing]
    fn ask_offers(&mut self, page: i32);

    /// Opens the shop on a page. `page.open()` does the same.
    fn open(&mut self, page: i32);

    /// Opens the shop on an offer. `offer.open()` does the same.
    fn open_offer(&mut self, page: i32, offer: i32);

    /// Opens the window that asks whether to buy an offer. Only the player can accept it.
    #[needs(Shop)]
    fn ask_to_buy(&mut self, page: i32, offer: i32);

    /// Opens the shop on what sells a furni, by its class or its name. It says whether the shop sells it.
    fn open_furni(&mut self, furni: &str) -> bool;
}
