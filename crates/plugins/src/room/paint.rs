use serde::{Deserialize, Serialize};

use crate::api::Scenery;
use crate::color::Color;
use crate::objects::{Dance, Effect, HandItem, Look, User};
use crate::room::{Bot, Direction, Furni, FurniClass, FurniId, Ghost, Pet};

/// Which things of the room. What enters later and fits is one of them too.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Things {
    /// Your avatar.
    Me,
    /// Every user but you.
    Users,
    /// Your friends.
    Friends,
    /// Every bot.
    Bots,
    /// Every pet.
    Pets,
    /// Every furni, on the floor and on the walls.
    Furni,
    /// The users, bots and pets with this name, in capitals or not.
    Named(String),
    /// The users who are dressed like this, but you.
    Wearing(Look),
    /// The users with this activity points or less, but you.
    PointsUpTo(i32),
    /// The billboards with adverts of the public rooms.
    Adverts,
    /// The furni of this owner.
    OwnedBy(String),
    /// The furni with this code: `class.things()` writes it for you.
    Class(String),
    /// One furni: `furni.things()` writes it for you.
    OneFurni(FurniId),
    /// One user, bot or pet by its place in the room: `user.things()` writes it for you.
    One(i32),
    /// A single ghost created by this plugin.
    Ghost(Ghost),
}

/// How something is seen, only by you: `Paint::new().tint(Color::RED).opacity(50)`.
///
/// What is not said stays as it was.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Paint {
    #[doc(hidden)]
    pub hidden: Option<bool>,
    #[doc(hidden)]
    pub opacity: Option<u8>,
    #[doc(hidden)]
    pub tint: Option<Color>,
    #[doc(hidden)]
    pub outline: Option<Color>,
    #[doc(hidden)]
    pub effect: Option<u32>,
    #[doc(hidden)]
    pub hand_item: Option<u32>,
    #[doc(hidden)]
    pub untouchable: Option<bool>,
}

impl Paint {
    /// Nothing painted yet.
    pub const fn new() -> Self {
        Self { hidden: None, opacity: None, tint: None, outline: None, effect: None, hand_item: None, untouchable: None }
    }

    /// Not seen, and clicks go through it.
    pub const fn hide(mut self) -> Self {
        self.hidden = Some(true);
        self
    }

    /// Seen, even when another paint of the plugin hides it.
    pub const fn show(mut self) -> Self {
        self.hidden = Some(false);
        self
    }

    /// How solid it is, from 0 (it cannot be seen) to 100.
    pub const fn opacity(mut self, percent: u8) -> Self {
        self.opacity = Some(if percent > 100 { 100 } else { percent });
        self
    }

    /// Seen as through a glass of this colour.
    pub const fn tint(mut self, color: Color) -> Self {
        self.tint = Some(color);
        self
    }

    /// With a line of this colour around it.
    pub const fn outline(mut self, color: Color) -> Self {
        self.outline = Some(color);
        self
    }

    /// With this effect. Only for users and bots.
    pub const fn effect(mut self, effect: &Effect) -> Self {
        self.effect = Some(effect.number);
        self
    }

    /// Without any effect. Only for users and bots.
    pub const fn no_effect(mut self) -> Self {
        self.effect = Some(0);
        self
    }

    /// With this in its hand. Only for users and bots.
    pub const fn hand_item(mut self, item: &HandItem) -> Self {
        self.hand_item = Some(item.number);
        self
    }

    /// Clicks go through it, to what is behind.
    pub const fn click_through(mut self) -> Self {
        self.untouchable = Some(true);
        self
    }

    /// Clicks stop at it, also when another paint or the player lets them go through.
    pub const fn clickable(mut self) -> Self {
        self.untouchable = Some(false);
        self
    }

    /// This paint with another one over it.
    pub fn over(self, last: Self) -> Self {
        Self {
            hidden: last.hidden.or(self.hidden),
            opacity: last.opacity.or(self.opacity),
            tint: last.tint.or(self.tint),
            outline: last.outline.or(self.outline),
            effect: last.effect.or(self.effect),
            hand_item: last.hand_item.or(self.hand_item),
            untouchable: last.untouchable.or(self.untouchable),
        }
    }
}

/// Something the client shows of a thing instead of what the hotel says: `user.pretend(Guise::Dance(Dance::Rollie))`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub enum Guise {
    /// Looking to this side. For users, bots and the furni of the floor.
    Direction(Direction),
    /// Dancing, or still with `Dance::Stop`. For users and bots.
    Dance(Dance),
    /// In this state, such as a lamp that is on. For furni.
    State(i32),
}

/// What can be seen in another way, only by you, until the plugin stops.
///
/// The last paint wins, so `Things::Users.hide()` and then `user.show()` leaves only that user.
pub trait Painted {
    /// What it is, to paint it later.
    fn things(&self) -> Things;

    /// Paints it. What the paint does not say stays as it was.
    fn paint(&self, paint: &Paint) {
        Scenery.paint(&self.things(), paint);
    }

    /// Takes away what the plugin painted on it. One user or one furni is then as usual, even when it was painted with others:
    /// after `Things::Users.hide()`, `user.clean()` shows that user.
    fn clean(&self) {
        Scenery.clean(&self.things());
    }

    /// Hides it. The clicks go through.
    fn hide(&self) {
        self.paint(&Paint::new().hide());
    }

    /// Shows it again.
    fn show(&self) {
        self.paint(&Paint::new().show());
    }

    /// Seen as through a glass of this colour.
    fn tint(&self, color: Color) {
        self.paint(&Paint::new().tint(color));
    }

    /// Draws a line of this colour around it.
    fn outline(&self, color: Color) {
        self.paint(&Paint::new().outline(color));
    }

    /// Makes it transparent, from 0 (it cannot be seen) to 100.
    fn opacity(&self, percent: u8) {
        self.paint(&Paint::new().opacity(percent));
    }

    /// Lets the clicks go through it, to what is behind: `Things::Me.click_through()`.
    fn click_through(&self) {
        self.paint(&Paint::new().click_through());
    }

    /// Makes the clicks stop at it, also when the player has chosen to click through the avatars.
    fn clickable(&self) {
        self.paint(&Paint::new().clickable());
    }

    /// Shows it as something it is not, until `clean`. Only you see it, and where it is and what it does are the same.
    fn pretend(&self, guise: Guise) {
        Scenery.pretend(&self.things(), guise);
    }

    /// Shows it looking to another side: `Things::Users.pretend_direction(Direction::South)`. Not for pets nor what is on a wall.
    fn pretend_direction(&self, direction: Direction) {
        self.pretend(Guise::Direction(direction));
    }

    /// Shows it dancing: `Things::Friends.pretend_dance(Dance::Rollie)`. Not for pets nor furni.
    fn pretend_dance(&self, dance: Dance) {
        self.pretend(Guise::Dance(dance));
    }

    /// Shows a furni in another state, such as on or open: `furni.pretend_state(1)`. Only for furni.
    fn pretend_state(&self, state: i32) {
        self.pretend(Guise::State(state));
    }

    /// Shows an effect on it, whether you have it or not: `Things::Me.pretend_effect(&effect)`. Not for pets nor furni.
    fn pretend_effect(&self, effect: &Effect) {
        self.paint(&Paint::new().effect(effect));
    }

    /// Shows something in its hand: `Things::Me.pretend_hand_item(&item)`. Not for pets nor furni.
    fn pretend_hand_item(&self, item: &HandItem) {
        self.paint(&Paint::new().hand_item(item));
    }
}

impl Painted for Things {
    fn things(&self) -> Things {
        self.clone()
    }
}

impl Painted for Furni {
    fn things(&self) -> Things {
        Things::OneFurni(self.id)
    }
}

impl Painted for Ghost {
    fn things(&self) -> Things {
        Things::Ghost(*self)
    }
}

impl Painted for FurniClass {
    fn things(&self) -> Things {
        Things::Class(self.code.clone())
    }
}

macro_rules! painted {
    ($($kind:ty),*) => {
        $(impl Painted for $kind {
            fn things(&self) -> Things {
                Things::One(self.index)
            }
        })*
    };
}

painted!(User, Bot, Pet);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_last_paint_wins_and_keeps_what_it_does_not_say() {
        let both = Paint::new().hide().opacity(200).over(Paint::new().show().tint(Color::RED));
        assert_eq!(both, Paint::new().show().opacity(100).tint(Color::RED));
        assert_eq!(Paint::new().click_through().over(Paint::new().clickable()), Paint::new().clickable());
    }
}
