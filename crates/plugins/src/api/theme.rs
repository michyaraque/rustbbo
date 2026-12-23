use crate::color::Color;
use crate::windows::ScreenPart;

/// The colours of the client. Everything goes back to how it was when the plugin stops.
#[plugin_macros::calls(Theme)]
#[while_drawing]
pub trait ThemeHost {
    /// Paints the frame of every window with a colour: `Theme.window_color(Some(Color::PINK))`. `None` gives back its own.
    fn window_color(&mut self, color: Option<Color>);

    /// How much the windows cover what is behind, from 20 to 100.
    fn window_opacity(&mut self, percent: u8);

    /// Paints the bottom bar with a colour. `None` gives back its own.
    fn bar_color(&mut self, color: Option<Color>);

    /// How much the bottom bar covers what is behind, from 0 to 100.
    fn bar_opacity(&mut self, percent: u8);

    /// Hides a part of the screen. `ScreenPart::Information.hide()` does the same.
    fn hide(&mut self, part: ScreenPart);

    /// Shows a part of the screen again. `ScreenPart::Information.show()` does the same.
    fn show(&mut self, part: ScreenPart);

    /// Paints the header of the windows that have one, such as the shop, the looks and the forums: `Theme.header_color(Some(Color::PINK))`. `None` gives back its own.
    fn header_color(&mut self, color: Option<Color>);
}
