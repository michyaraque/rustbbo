pub mod bitmap;
mod drawing;
mod floor;
mod pointer;
mod spiral;
#[cfg(test)]
mod tests;
mod view;

pub use self::drawing::{DrawMode, FloorDrawing, StrokeKind};
pub use self::floor::{Floor, Size};
