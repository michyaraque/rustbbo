use crate::rooms::{LookIn, RoomList};

/// The navigator, which finds rooms.
#[plugin_macros::calls(Navigator)]
pub trait NavigatorHost {
    /// Looks for rooms without opening the navigator: `Navigator.ask(LookIn::Tag, "games")`. They arrive in the event `found_rooms`.
    #[needs(Navigator)]
    #[while_drawing]
    fn ask(&mut self, look_in: LookIn, words: &str);

    /// Asks for what a tab of the navigator has now. It arrives in the event `found_rooms`.
    #[needs(Navigator)]
    #[while_drawing]
    fn ask_list(&mut self, list: RoomList);

    /// Opens the navigator on one of its tabs.
    fn open(&mut self, list: RoomList);

    /// Opens the navigator with a search already written.
    fn open_search(&mut self, look_in: LookIn, words: &str);

    /// The numbers of your favourite rooms, when the hotel has said them.
    #[needs(Navigator)]
    fn favourites(&mut self) -> Vec<i32>;

    /// Adds a room to your favourites.
    #[needs(Navigator)]
    fn add_favourite(&mut self, room: i32);

    /// Takes a room out of your favourites.
    #[needs(Navigator)]
    fn remove_favourite(&mut self, room: i32);
}
