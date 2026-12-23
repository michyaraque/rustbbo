/// A number a slider can change.
pub trait Number: Copy {
    #[doc(hidden)]
    const STEP: f64;

    #[doc(hidden)]
    fn to_f64(self) -> f64;
    #[doc(hidden)]
    fn from_f64(value: f64) -> Self;
}

macro_rules! numbers {
    ($($number:ty = $step:literal),*) => {
        $(impl Number for $number {
            const STEP: f64 = $step;

            fn to_f64(self) -> f64 {
                self as f64
            }

            fn from_f64(value: f64) -> Self {
                value as Self
            }
        })*
    };
}

numbers!(u8 = 1.0, u16 = 1.0, u32 = 1.0, i32 = 1.0, usize = 1.0, f32 = 0.0, f64 = 0.0);
