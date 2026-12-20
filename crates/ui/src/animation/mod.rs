pub mod color;
pub mod easing;
pub mod fade;
pub mod motion;
pub mod scalar;
pub mod tween;

pub use color::AnimatedColor;
pub use fade::{DelayedFade, Fading};
pub use scalar::{AnimatedScalar, Dynamics};
pub use tween::Tween;
