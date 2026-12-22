use assets::gamedata::Variables;
use room::color::{hsl_to_rgb, rgb_to_hsl};
use ui::window::Window;

use crate::modules::game_furni::dialog::Dialog;
use crate::modules::game_furni::hex_color;
use crate::modules::game_furni::slider::{self, AREA, Slider};

pub const HEX_FIELD: &str = "hex_color";
const APPLY: &str = "apply_button";
pub const PREVIEW: &str = "color_preview_bitmap";
const TRACKS: [&[&str; 2]; 3] = [&["hue_container", AREA], &["saturation_container", AREA], &["lightness_container", AREA]];
const SPAN: (i32, i32) = (0, 255);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Click {
    Close,
    Apply,
    OnOff,
    Hex,
}

pub fn classify(path: &[String]) -> Option<Click> {
    path.iter().rev().find_map(|name| match name.as_str() {
        "header_button_close" => Some(Click::Close),
        APPLY => Some(Click::Apply),
        "on_off_button" => Some(Click::OnOff),
        HEX_FIELD => Some(Click::Hex),
        _ => None,
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Tone(pub [i32; 3]);

impl Tone {
    pub fn color(self) -> u32 {
        let [hue, saturation, lightness] = self.0.map(|channel| (channel & 255) as u32);
        hsl_to_rgb((hue << 16) | (saturation << 8) | lightness)
    }

    pub fn of_color(rgb: u32) -> Self {
        let [_, hue, saturation, lightness] = rgb_to_hsl(rgb).to_be_bytes().map(i32::from);
        Self([hue, saturation, lightness])
    }
}

pub struct TonerView {
    pub dialog: Dialog,
    pub tone: Tone,
    sliders: [Slider; 3],
}

pub fn build(layout: &ui::layout::Layout, texts: &Variables) -> Window {
    let mut window = Window::new(layout.root.clone());
    if let Some(text) = texts.get("widget.color.hex") {
        window.caption("hex_color_label", text);
    }
    if let Some(field) = window.node_mut(HEX_FIELD) {
        field.vars.insert("max_chars".into(), hex_color::MAX_CHARS.into());
    }
    window
}

impl TonerView {
    pub fn new(mut dialog: Dialog, tone: Tone) -> Self {
        let sliders = TRACKS.map(|track| Slider::painted(&mut dialog.window, track));
        let mut view = Self { dialog, tone, sliders };
        view.show(tone);
        view
    }

    pub fn show(&mut self, tone: Tone) {
        self.tone = tone;
        for (slider, value) in self.sliders.iter().zip(tone.0) {
            slider.place(&mut self.dialog.window, slider::position_of(value, SPAN, slider.range()));
        }
    }

    pub fn enable_apply(&mut self, enabled: bool) {
        self.dialog.window.enable(APPLY, enabled);
    }

    pub fn grab(&mut self, x: i32, y: i32) -> bool {
        self.sliders.iter_mut().any(|slider| slider.grab(&self.dialog.window, x, y))
    }

    pub fn is_sliding(&self) -> bool {
        self.sliders.iter().any(Slider::is_grabbed)
    }

    pub fn drag(&mut self, x: i32) -> bool {
        let Some(at) = self.sliders.iter().position(Slider::is_grabbed) else { return false };
        let slider = &self.sliders[at];
        let moved = slider.drag(&mut self.dialog.window, x);
        if moved {
            self.tone.0[at] = slider::value_at(slider.position(&self.dialog.window), SPAN, slider.range());
        }
        moved
    }

    pub fn release(&mut self) {
        for slider in &mut self.sliders {
            slider.release();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tones_convert_to_colours_and_back() {
        let red = Tone::of_color(0xFF0000);
        assert_eq!((red, red.color()), (Tone([255, 255, 128]), 0xFF0101));
        assert_eq!(Tone([0, 0, 255]).color(), 0xFFFFFF);
        assert_eq!(Tone::of_color(0), Tone([0, 0, 0]));
    }

    #[test]
    fn clicks_find_their_control() {
        let path = |names: &[&str]| names.iter().map(ToString::to_string).collect::<Vec<_>>();
        assert_eq!(classify(&path(&["backgroundcolor_ui", "apply_button", "_BTN_TEXT"])), Some(Click::Apply));
        assert_eq!(classify(&path(&["backgroundcolor_ui", "hue_container"])), None);
    }
}
