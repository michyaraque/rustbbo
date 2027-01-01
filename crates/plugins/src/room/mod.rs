//! The room and what is in it.

mod avatars;
mod furni;
mod ghost;
mod info;
mod light;
mod paint;
mod spot;
mod target;

pub use self::avatars::{Bot, InRoom, Index, Pet, Pose, Spot};
pub use self::furni::{Alike, CarriedSpot, Direction, Furni, FurniClass, FurniId, FurniLook, FurniShape, Photo};
pub use self::spot::{FurniSpot, WallSide, WallSpot};
pub use self::ghost::{Ghost, GhostId};
pub use self::info::RoomInfo;
pub use self::light::{Atmosphere, Light, LightId};
pub use self::paint::{Cursor, Guise, NameTag, Paint, Painted, Things};
pub use self::target::{Held, Target};
