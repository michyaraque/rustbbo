pub mod color;
pub mod easing;
pub mod fade;
pub mod glide;
pub mod motion;
pub mod scalar;
pub mod tween;
pub mod wiggle;

pub use color::AnimatedColor;
pub use fade::{DelayedFade, Fading};
pub use glide::{Glide, Pace};
pub use scalar::{AnimatedScalar, Dynamics};
pub use tween::Tween;
pub use wiggle::Wiggle;
