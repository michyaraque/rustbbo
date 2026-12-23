use super::Client;
use crate::api::{Expression, Sign, WiredOwner, WiredValue};
use crate::events::{Arrived, Doorbell, Event, Expressed, Moved, Posed, Signed, UserArrived, UserMoved, WiredValueChange};
use crate::objects::Tile;
use crate::program::Program;
use crate::room::{Direction, Pose, Spot};

pub(super) const DOOR: Spot = Spot { tile: Tile { x: 0, y: 0 }, height: 0.0, direction: Direction::South, pose: Pose::Stand };

/// What the avatars and the wired of the room do.
impl<P: Program> Client<P> {
    /// Somebody of the room, or you with your name, walks to a tile and stops there.
    #[track_caller]
    pub fn walks(&mut self, name: &str, tile: impl Into<Tile>) {
        let (user, to) = (self.user(name), tile.into());
        self.poses(name, Pose::Stand);
        let from = std::mem::replace(&mut self.world().spots.entry(user.index).or_insert(DOOR).tile, to);
        if user.is_me {
            self.hears(Moved { from, to, is_walking: true }.into());
        }
        self.hears(UserMoved { user: user.clone(), from, to, is_walking: true }.into());
        if user.is_me {
            self.hears(Arrived { tile: to }.into());
        }
        self.hears(UserArrived { user, tile: to }.into());
    }

    /// Somebody of the room sits down, lies down or stands up: `client.poses("Pip", Pose::Sit)`.
    #[track_caller]
    pub fn poses(&mut self, name: &str, pose: Pose) {
        let user = self.user(name);
        let before = std::mem::replace(&mut self.world().spots.entry(user.index).or_insert(DOOR).pose, pose);
        if before != pose {
            self.hears(Posed { user, pose, before }.into());
        }
    }

    /// Somebody of the room holds a sign up.
    #[track_caller]
    pub fn holds_sign(&mut self, name: &str, sign: Sign) {
        let user = self.user(name);
        self.hears(Signed { user, sign }.into());
    }

    /// Somebody of the room makes a gesture.
    #[track_caller]
    pub fn expresses(&mut self, name: &str, expression: Expression) {
        let user = self.user(name);
        self.hears(Expressed { user, expression }.into());
    }

    /// Somebody rings at the door of your room.
    #[track_caller]
    pub fn rings(&mut self, name: &str) -> Doorbell {
        self.happens(Doorbell::new(name.to_owned()))
    }

    /// A variable of the wired is worth this for a user, a furni or `WiredOwner::Room` from now on, and the plugin is told
    /// when it was worth something else.
    #[track_caller]
    pub fn wired_value(&mut self, owner: impl Into<WiredOwner>, name: &str, value: i64) {
        let owner = owner.into();
        let now = WiredValue { name: name.to_owned(), value, text: None };
        let before = {
            let mut world = self.world();
            let at = world.wired.iter().position(|(whose, known)| *whose == owner && known.name == name);
            let before = at.map(|at| world.wired.remove(at).1);
            world.wired.push((owner, now.clone()));
            before
        };
        if before.as_ref() != Some(&now) {
            self.hears(Event::from(WiredValueChange { owner, now: Some(now), before }));
        }
    }
}
