/// Your collectibles.
#[plugin_macros::calls(Collectibles)]
pub trait CollectiblesHost {
    /// Asks the hotel for your collections. They arrive later at the event `collections`.
    #[needs(Inventory)]
    #[while_drawing]
    fn ask(&mut self);
}
