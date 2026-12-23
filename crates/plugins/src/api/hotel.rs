choices! {
    /// A hotel, by the end of its address.
    HotelName {
        /// The one in English, `.com`.
        Com,
        /// The Dutch one, `.nl`.
        Nl,
        /// The German one, `.de`.
        De,
        /// The French one, `.fr`.
        Fr,
        /// The Italian one, `.it`.
        It,
        /// The Spanish one, `.es`.
        Es,
        /// The Finnish one, `.fi`.
        Fi,
        /// The Brazilian one, `.com.br`.
        ComBr,
        /// The Turkish one, `.com.tr`.
        ComTr,
    }
}

/// The hotel where the client is.
#[plugin_macros::calls(Hotel)]
pub trait HotelHost {
    /// Which one it is, when it is one of the usual ones.
    fn name(&mut self) -> Option<HotelName>;

    /// The code of its language, like `en` or `es`.
    fn language(&mut self) -> String;

    /// How many people are connected, when the hotel has said it.
    fn online(&mut self) -> Option<i32>;

    /// How long the hotel takes to answer, in milliseconds, once it is known.
    fn ping(&mut self) -> Option<u32>;

    /// How many pictures the client draws each second now.
    fn fps(&mut self) -> u32;

    /// The version of this client.
    fn version(&mut self) -> String;

    /// A text of the plugin in the language of the player, from its folder `texts`. What a window, a notice or a
    /// notification shows is already translated: this is for a text made of others.
    fn translate(&mut self, text: &str) -> String;

    /// A text of the hotel by its key, in its language: `Hotel.text("navigator.title")`.
    fn text(&mut self, key: &str) -> Option<String>;
}
