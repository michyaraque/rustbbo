use crate::objects::{Effect, HandItem};
use crate::room::Spot;

/// The avatars of the room, by their place in it: `user.index`.
#[plugin_macros::calls(Avatar)]
pub trait AvatarHost {
    /// Gives what you have in your hand to a user or a pet. `user.give_hand_item()` does the same.
    #[needs(Interact)]
    fn give_hand_item(&mut self, index: i32);

    /// Everything that can be in a hand and has a name. `HandItem::all()` does the same.
    fn hand_items(&mut self) -> Vec<HandItem>;

    /// Every effect that has a name. `Effect::all()` does the same.
    fn effects(&mut self) -> Vec<Effect>;

    /// Where a user, bot or pet is and where it looks. `user.spot()` does the same.
    fn spot(&mut self, index: i32) -> Option<Spot>;

    /// Clicks a user, bot or pet. `user.click()` does the same.
    #[needs(Click)]
    fn click(&mut self, index: i32);
}
