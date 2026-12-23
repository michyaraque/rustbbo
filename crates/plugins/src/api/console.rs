/// What the author of the plugin reads while they try it.
#[plugin_macros::calls(Console)]
#[while_drawing]
pub trait ConsoleHost {
    /// Writes a line in the terminal and in the developer window. `log!("walked to {}", step.tile)` is easier.
    fn log(&mut self, text: &str);
}

/// Writes a line in the terminal of `cargo plugin dev` and in the developer window: `log!("walked to {}", step.tile)`.
#[macro_export]
macro_rules! log {
    ($($text:tt)+) => {
        $crate::api::Console.log(&::std::format!($($text)+))
    };
}
