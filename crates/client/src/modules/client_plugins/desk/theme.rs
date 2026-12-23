use plugins::api::ThemeHost;
use plugins::color::Color;
use plugins::windows::ScreenPart;

use super::{Desk, Wish};
use crate::modules::client_plugins::theme::ThemeChange;

impl ThemeHost for Desk<'_, '_> {
    fn window_color(&mut self, color: Option<Color>) {
        self.wishes.push(Wish::Theme(ThemeChange::WindowColor(color)));
    }

    fn header_color(&mut self, color: Option<Color>) {
        self.wishes.push(Wish::Theme(ThemeChange::HeaderColor(color)));
    }

    fn window_opacity(&mut self, percent: u8) {
        self.wishes.push(Wish::Theme(ThemeChange::WindowOpacity(percent)));
    }

    fn bar_color(&mut self, color: Option<Color>) {
        self.wishes.push(Wish::Theme(ThemeChange::BarColor(color)));
    }

    fn hide(&mut self, part: ScreenPart) {
        self.wishes.push(Wish::Theme(ThemeChange::Hide(part)));
    }

    fn show(&mut self, part: ScreenPart) {
        self.wishes.push(Wish::Theme(ThemeChange::Show(part)));
    }

    fn bar_opacity(&mut self, percent: u8) {
        self.wishes.push(Wish::Theme(ThemeChange::BarOpacity(percent)));
    }
}
