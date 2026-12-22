use assets::gamedata::Variables;
use ui::window::Window;

use crate::modules::game_furni::dialog::Dialog;
use crate::modules::game_furni::slider::{BUTTON, Slider};

const SLIDER: &str = "slider";
const SLIDER_METERS: f64 = 10.0;
const CENTIMETERS: f64 = 100.0;
pub const INPUT: &str = "input_height";
const MULTI_WALK: &str = "multiwalk_checkbox";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Click {
    Close,
    Floor,
    AboveStack,
    MoveDown,
    MoveUp,
    Handle,
    Track,
    MultiWalk,
    Input,
}

pub fn classify(path: &[String]) -> Option<Click> {
    path.iter().rev().find_map(|name| match name.as_str() {
        "header_button_close" => Some(Click::Close),
        "button_floor_level" => Some(Click::Floor),
        "button_above_stack" => Some(Click::AboveStack),
        "button_move_down" => Some(Click::MoveDown),
        "button_move_up" => Some(Click::MoveUp),
        BUTTON => Some(Click::Handle),
        SLIDER => Some(Click::Track),
        MULTI_WALK => Some(Click::MultiWalk),
        INPUT => Some(Click::Input),
        _ => None,
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tile {
    Stack,
    Walk { several: bool },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Steps {
    Centimeters,
    Meters,
}

pub fn parse_height(text: &str) -> f64 {
    let text = text.trim_start();
    let mut dots = 0;
    let end = text.find(|c: char| {
        dots += usize::from(c == '.');
        !(c.is_ascii_digit() || (c == '.' && dots == 1))
    });
    text[..end.unwrap_or(text.len())].parse().unwrap_or(0.0)
}

pub fn centimeters(text: &str) -> i32 {
    (parse_height(text) * CENTIMETERS) as i32
}

fn position_of(height: f64, range: i32) -> i32 {
    (f64::from(range) * (height / SLIDER_METERS).min(1.0)) as i32
}

fn height_at(position: i32, range: i32, steps: Steps) -> f64 {
    let scale = match steps {
        Steps::Centimeters => CENTIMETERS,
        Steps::Meters => 1.0,
    };
    (f64::from(position) / f64::from(range) * SLIDER_METERS * scale).trunc() / scale
}

pub struct StackHeightView {
    pub dialog: Dialog,
    pub slider: Slider,
    pub several_walk: bool,
}

impl StackHeightView {
    pub fn new(dialog: Dialog) -> Self {
        let slider = Slider::new(&dialog.window, &[SLIDER]);
        Self { dialog, slider, several_walk: false }
    }

    pub fn show_tile(&mut self, texts: &Variables, tile: Tile) {
        let window = &mut self.dialog.window;
        window.visible = true;
        window.show("walktile_container", tile != Tile::Stack);
        let (min, max) = window.root.height_limits;
        let width = window.root.rect.w;
        let (kind, height) = match tile {
            Tile::Stack => ("stack", min),
            Tile::Walk { .. } => ("walk", max),
        };
        window.root.resize(width, height);
        let text = |part: &str| texts.get(&format!("widget.custom.{kind}.height.{part}")).unwrap_or_default();
        window.root.set_caption(&text("title"));
        window.caption("height_text", text("text"));
        if let Tile::Walk { several } = tile {
            self.set_several_walk(several);
        }
    }

    pub fn set_several_walk(&mut self, several: bool) {
        self.several_walk = several;
        self.dialog.window.select(MULTI_WALK, several);
    }

    pub fn follow(&mut self, text: &str) {
        let x = position_of(parse_height(text), self.slider.range());
        self.slider.place(&mut self.dialog.window, x);
    }

    pub fn jump(&mut self, x: i32) {
        let local = self.slider.local(&self.dialog.window, x);
        self.slider.place(&mut self.dialog.window, local);
    }

    pub fn height(&self, steps: Steps) -> String {
        height_at(self.slider.position(&self.dialog.window), self.slider.range(), steps).to_string()
    }
}

pub fn build(layout: &ui::layout::Layout) -> Window {
    Window::new(layout.root.clone())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn typed_heights_read_like_a_lenient_number() {
        assert_eq!(["1.5", "2.", ".5", "1.2.3", "", "."].map(parse_height), [1.5, 2.0, 0.5, 1.2, 0.0, 0.0]);
        assert_eq!([centimeters("1.5"), centimeters("1.15"), centimeters("80")], [150, 114, 8000]);
    }

    #[test]
    fn the_slider_covers_ten_meters() {
        assert_eq!([position_of(0.0, 186), position_of(5.0, 186), position_of(40.0, 186)], [0, 93, 186]);
        assert_eq!(height_at(100, 186, Steps::Centimeters).to_string(), "5.37");
        assert_eq!(height_at(100, 186, Steps::Meters).to_string(), "5");
        assert_eq!(height_at(186, 186, Steps::Centimeters).to_string(), "10");
    }

    #[test]
    fn the_handle_is_not_the_track() {
        let path = |names: &[&str]| names.iter().map(ToString::to_string).collect::<Vec<_>>();
        assert_eq!(classify(&path(&["", SLIDER, BUTTON])), Some(Click::Handle));
        assert_eq!(classify(&path(&["", SLIDER])), Some(Click::Track));
        assert_eq!(classify(&path(&["", "height_text"])), None);
    }
}
