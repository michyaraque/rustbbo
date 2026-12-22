#[cfg(not(target_family = "wasm"))]
mod native;
#[cfg(target_family = "wasm")]
mod web;

#[cfg(not(target_family = "wasm"))]
pub use native::{Models, cached};
#[cfg(target_family = "wasm")]
pub use web::{Models, cached};
