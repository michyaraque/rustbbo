use ui::layout::localize;

use super::pixels::{Blend, ColorMatrix};

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum EffectKind {
    Matrix(ColorMatrix),
    Composite(Blend),
    Frame,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FilterType {
    Color,
    Composite,
}

#[derive(Debug, PartialEq)]
pub struct Effect {
    pub name: &'static str,
    pub level: i32,
    pub kind: EffectKind,
}

const fn matrix(name: &'static str, level: i32, matrix: [f64; 20]) -> Effect {
    Effect { name, level, kind: EffectKind::Matrix(ColorMatrix(matrix)) }
}

const fn composite(name: &'static str, level: i32, blend: Blend) -> Effect {
    Effect { name, level, kind: EffectKind::Composite(blend) }
}

const fn frame(name: &'static str, level: i32) -> Effect {
    Effect { name, level, kind: EffectKind::Frame }
}

impl FilterType {
    pub const ALL: [Self; 2] = [Self::Color, Self::Composite];

    pub fn name(self) -> &'static str {
        match self {
            Self::Color => "colormatrix",
            Self::Composite => "composite",
        }
    }

    pub fn icon(self) -> &'static str {
        match self {
            Self::Color => "camera_icon_colorfilter",
            Self::Composite => "camera_icon_compositefilter",
        }
    }

    pub fn lists(self, kind: EffectKind) -> bool {
        matches!((self, kind), (Self::Color, EffectKind::Matrix(_)) | (Self::Composite, EffectKind::Composite(_)))
    }
}

impl Effect {
    pub fn description(&self, text: impl Fn(&str) -> Option<String>) -> String {
        let key = format!("camera.effect.name.{}", self.name);
        text(&key).map_or_else(|| self.name.to_string(), |t| localize(&t, &text))
    }
}

pub fn available(names: &str) -> impl Iterator<Item = &'static Effect> {
    EFFECTS.iter().filter(move |effect| names.split(',').any(|name| name.trim() == effect.name))
}

const EFFECTS: [Effect; 40] = [
    matrix("dark_sepia", 0, [0.4, 0.4, 0.1, 0.0, 110.0, 0.3, 0.4, 0.1, 0.0, 30.0, 0.3, 0.2, 0.1, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0]),
    matrix("increase_saturation", 0, [2.0, -0.5, -0.5, 0.0, 0.0, -0.5, 2.0, -0.5, 0.0, 0.0, -0.5, -0.5, 2.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0]),
    matrix("increase_contrast", 0, [1.5, 0.0, 0.0, 0.0, -50.0, 0.0, 1.5, 0.0, 0.0, -50.0, 0.0, 0.0, 1.5, 0.0, -50.0, 0.0, 0.0, 0.0, 1.5, 0.0]),
    composite("shadow_multiply_02", 0, Blend::Multiply),
    matrix("color_1", 1, [0.393, 0.769, 0.189, 0.0, 0.0, 0.349, 0.686, 0.168, 0.0, 0.0, 0.272, 0.534, 0.131, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0]),
    matrix("hue_bright_sat", 1, [1.0, 0.6, 0.2, 0.0, -50.0, 0.2, 1.0, 0.6, 0.0, -50.0, 0.6, 0.2, 1.0, 0.0, -50.0, 0.0, 0.0, 0.0, 1.0, 0.0]),
    composite("hearts_hardlight_02", 1, Blend::HardLight),
    composite("texture_overlay", 1, Blend::Overlay),
    composite("pinky_nrm", 1, Blend::Normal),
    matrix("color_2", 2, [0.333, 0.333, 0.333, 0.0, 0.0, 0.333, 0.333, 0.333, 0.0, 0.0, 0.333, 0.333, 0.333, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0]),
    matrix("night_vision", 2, [0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.1, 0.0, 0.0, -50.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0]),
    composite("stars_hardlight_02", 2, Blend::HardLight),
    composite("coffee_mpl", 2, Blend::Multiply),
    composite("security_hardlight", 3, Blend::HardLight),
    composite("bluemood_mpl", 3, Blend::Multiply),
    composite("rusty_mpl", 3, Blend::Multiply),
    matrix("decr_conrast", 4, [0.5, 0.0, 0.0, 0.0, 50.0, 0.0, 0.5, 0.0, 0.0, 50.0, 0.0, 0.0, 0.5, 0.0, 50.0, 0.0, 0.0, 0.0, 1.0, 0.0]),
    matrix("green_2", 4, [0.5, 0.5, 0.5, 0.0, 0.0, 0.5, 0.5, 0.5, 0.0, 90.0, 0.5, 0.5, 0.5, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0]),
    composite("alien_hrd", 4, Blend::HardLight),
    matrix("color_3", 5, [0.609, 0.609, 0.082, 0.0, 0.0, 0.309, 0.609, 0.082, 0.0, 0.0, 0.309, 0.609, 0.082, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0]),
    matrix("color_4", 5, [0.8, -0.8, 1.0, 0.0, 70.0, 0.8, -0.8, 1.0, 0.0, 70.0, 0.8, -0.8, 1.0, 0.0, 70.0, 0.0, 0.0, 0.0, 1.0, 0.0]),
    composite("toxic_hrd", 5, Blend::HardLight),
    matrix("hypersaturated", 6, [2.0, -1.0, 0.0, 0.0, 0.0, -1.0, 2.0, 0.0, 0.0, 0.0, 0.0, -1.0, 2.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0]),
    matrix("Yellow", 6, [1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0]),
    composite("misty_hrd", 6, Blend::HardLight),
    matrix("x_ray", 7, [0.0, 1.2, 0.0, 0.0, -100.0, 0.0, 2.0, 0.0, 0.0, -120.0, 0.0, 2.0, 0.0, 0.0, -120.0, 0.0, 0.0, 0.0, 1.0, 0.0]),
    matrix("decrease_saturation", 7, [0.7, 0.2, 0.2, 0.0, 0.0, 0.2, 0.7, 0.2, 0.0, 0.0, 0.2, 0.2, 0.7, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0]),
    composite("drops_mpl", 8, Blend::Multiply),
    composite("shiny_hrd", 9, Blend::HardLight),
    composite("glitter_hrd", 10, Blend::HardLight),
    frame("frame_gold", 999),
    frame("frame_gray_4", 999),
    frame("frame_black_2", 999),
    frame("frame_wood_2", 999),
    frame("finger_nrm", 999),
    matrix("color_5", 999, [3.309, 0.609, 1.082, 0.2, 0.0, 0.309, 0.609, 0.082, 0.0, 0.0, 1.309, 0.609, 0.082, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0]),
    matrix("black_white_negative", 999, [-0.5, -0.5, -0.5, 0.0, 255.0, -0.5, -0.5, -0.5, 0.0, 255.0, -0.5, -0.5, -0.5, 0.0, 255.0, 0.0, 0.0, 0.0, 1.0, 0.0]),
    matrix("blue", 999, [0.5, 0.5, 0.5, 0.0, -255.0, 0.5, 0.5, 0.5, 0.0, -170.0, 0.5, 0.5, 0.5, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0]),
    matrix("red", 999, [0.5, 0.5, 0.5, 0.0, 0.0, 0.5, 0.5, 0.5, 0.0, -170.0, 0.5, 0.5, 0.5, 0.0, -170.0, 0.0, 0.0, 0.0, 1.0, 0.0]),
    matrix("green", 999, [0.5, 0.5, 0.5, 0.0, -170.0, 0.5, 0.5, 0.5, 0.0, 0.0, 0.5, 0.5, 0.5, 0.0, -170.0, 0.0, 0.0, 0.0, 1.0, 0.0]),
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn available_effects_keep_the_reference_order() {
        let names: Vec<&str> = available("glitter_hrd, dark_sepia,frame_gold,unknown").map(|e| e.name).collect();
        assert_eq!(names, ["dark_sepia", "glitter_hrd", "frame_gold"]);
    }

    #[test]
    fn frames_are_never_listed() {
        let frame = available("frame_gold").next().unwrap();
        assert!(FilterType::ALL.iter().all(|t| !t.lists(frame.kind)));
        assert_eq!((frame.kind, frame.level), (EffectKind::Frame, 999));
    }
}
