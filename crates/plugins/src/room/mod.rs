//! The room and what is in it.

mod avatars;
mod furni;
mod info;
mod paint;
mod target;

pub use self::avatars::{Bot, InRoom, Index, Pet, Pose, Spot};
pub use self::furni::{Direction, Furni, FurniClass, FurniId, FurniShape, Ghost, GhostPosition, Photo};
pub use self::info::RoomInfo;
pub use self::paint::{Guise, Paint, Painted, Things};
pub use self::target::{Held, Target};
