mod figure;
mod object;
mod visualization;

pub use figure::{DEFAULT_COLOR, PetCustomPart, PetFigureData, parse_int};
pub use object::{POSTURE_DEFAULT, PetObject};
pub use visualization::{PetSprite, PetVisualization};

#[cfg(test)]
mod tests;
