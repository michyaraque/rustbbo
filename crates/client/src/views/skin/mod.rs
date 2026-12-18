mod controls;
mod skins;

pub use controls::CONTROLS;
pub use skins::SKINS;

pub const ELEMENTS: &str = include_str!("elements.css");
