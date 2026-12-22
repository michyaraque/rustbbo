use render::{Quad, TexRect};

use super::super::form::{Control, ControlId, Form};
use super::super::hit::Hit;
use super::drawing::{FloorDrawing, Image, Sprite};
use crate::content::UiContent;
use crate::engine::assets::AssetStore;

const TILE: &str = "floor_editor_tile_base_png";
const ROOT_TILE: &str = "floor_editor_tile_entry_png";
const BORDERS: [&str; 8] = [
    "fp_border_N_png",
    "fp_border_NE_png",
    "fp_border_E_png",
    "fp_border_SE_png",
    "fp_border_S_png",
    "fp_border_SW_png",
    "fp_border_W_png",
    "fp_border_NW_png",
];
const TAKEN: u32 = 0x0066CC;
const UNTAKEN: u32 = 0x333333;

pub fn asset(image: Image) -> &'static str {
    match image {
        Image::Taken | Image::Untaken => TILE,
        Image::Root => ROOT_TILE,
        Image::Border(i) => BORDERS[i],
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Key {
    control: ControlId,
    revision: u64,
    epoch: u64,
}

#[derive(Default)]
pub struct FloorBitmap {
    key: Option<Key>,
    name: String,
    quads: Vec<Quad>,
}

impl FloorBitmap {
    pub fn reset(&mut self) {
        self.key = None;
        self.quads.clear();
    }

    pub fn named(&self) -> Option<(&str, &[Quad])> {
        self.key.map(|_| (self.name.as_str(), self.quads.as_slice()))
    }

    pub fn refresh(&mut self, form: &Form, ui: &UiContent, assets: &mut AssetStore, white: TexRect) {
        let drawing = form.controls.iter().enumerate().find_map(|(i, c)| match c {
            Control::Floor(drawing) => Some((ControlId(i), drawing.as_ref())),
            _ => None,
        });
        let Some((control, drawing)) = drawing else { return };
        let key = Key { control, revision: drawing.revision(), epoch: assets.epoch() };
        if self.key == Some(key) {
            return;
        }
        self.reset();
        self.name = Hit::Floor(control).name();
        let texture = |image| {
            let name = asset(image);
            assets.image(name, || ui.url(name))
        };
        if paint(drawing, form.metrics().advanced_background_color, white, texture, &mut self.quads) {
            self.key = Some(key);
        }
    }
}

fn paint(
    drawing: &FloorDrawing,
    background: u32,
    white: TexRect,
    mut texture: impl FnMut(Image) -> Option<TexRect>,
    out: &mut Vec<Quad>,
) -> bool {
    let (Some(tile), Some(root)) = (texture(Image::Taken), texture(Image::Root)) else { return false };
    let mut borders = [TexRect::default(); BORDERS.len()];
    for (i, slot) in borders.iter_mut().enumerate() {
        let Some(border) = texture(Image::Border(i)) else { return false };
        *slot = border;
    }
    let of = |image| match image {
        Image::Taken | Image::Untaken => tile,
        Image::Root => root,
        Image::Border(i) => borders[i],
    };
    let picture = drawing.picture(|image| (i32::from(of(image).w), i32::from(of(image).h)));
    out.push(Quad::sprite(white, 0.0, 0.0, false).scaled(picture.width as f32, picture.height as f32).tint(background, 255));
    out.extend(picture.sprites.iter().map(|&Sprite { image, x, y }| {
        let quad = Quad::sprite(of(image), x as f32, y as f32, false);
        match image {
            Image::Taken => quad.tint(TAKEN, 255),
            Image::Untaken => quad.tint(UNTAKEN, 255),
            Image::Root | Image::Border(_) => quad,
        }
    }));
    true
}
