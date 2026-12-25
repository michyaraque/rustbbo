//! The room and what is in it.

mod avatars;
mod furni;
mod ghost;
mod info;
mod light;
mod paint;
mod target;

pub use self::avatars::{Bot, InRoom, Index, Pet, Pose, Spot};
pub use self::furni::{Direction, Furni, FurniClass, FurniId, FurniShape, Photo};
pub use self::ghost::{Ghost, GhostId};
pub use self::info::RoomInfo;
pub use self::light::{Atmosphere, Light, LightId};
pub use self::paint::{Guise, Paint, Painted, Things};
pub use self::target::{Held, Target};
