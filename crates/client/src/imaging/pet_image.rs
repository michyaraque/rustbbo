use std::fmt::Write;

use assets::furni::Ink;
use assets::gamedata::Gamedata;
use proto::messages::{PetCustomPart, PetFigure};
use render::{Blend, Quad, TexRect};
use room::pet::{PetFigureData, PetObject, PetSprite, PetVisualization, parse_int};

use crate::engine::assets::AssetStore;

pub const KEY_PREFIX: &str = "pet/";
const IMAGE_TIME_MS: f64 = 0.0;
const IMAGE_SEED: u64 = 0x5EED;
const HEAD_ONLY: &str = " head";

#[derive(Debug, Clone, Copy)]
pub struct PetLook<'a> {
    pub figure: &'a PetFigure,
    pub direction: i32,
    pub scale: i32,
    pub full_body: bool,
    pub posture: Option<&'a str>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ImageSize {
    pub w: i32,
    pub h: i32,
}

#[derive(Default)]
pub struct PetImages {
    figure: String,
    key: String,
    palette_key: String,
    order: Vec<PetSprite>,
    used: Vec<String>,
}

pub fn figure_string(figure: &PetFigure, full_body: bool, out: &mut String) {
    out.clear();
    let color = parse_int(&figure.color, 16).unwrap_or(0);
    let _ = write!(out, "{} {} {:x}", figure.type_id, figure.palette_id, color);
    if !full_body {
        out.push_str(HEAD_ONLY);
    }
    let _ = write!(out, " {}", figure.custom_parts.len());
    for p in &figure.custom_parts {
        let _ = write!(out, " {} {} {}", p.layer_id, p.part_id, p.palette_id);
    }
}

impl PetImages {
    pub fn render(&mut self, assets: &mut AssetStore, gamedata: &Gamedata, look: PetLook, out: &mut Vec<Quad>) -> Option<ImageSize> {
        out.clear();
        let name = gamedata.pets.name(look.figure.type_id)?;
        self.key.clear();
        let _ = write!(self.key, "{KEY_PREFIX}{name}");
        self.used.clear();
        self.used.push(self.key.clone());
        figure_string(look.figure, look.full_body, &mut self.figure);
        let mut object = PetObject::new(&self.figure, look.direction, false);
        if let Some(posture) = look.posture {
            object.set_posture(posture);
        }
        let mut visualization = PetVisualization::new(IMAGE_SEED);
        let loaded = assets.pet(&self.key, name, gamedata)?;
        visualization.update(name, &loaded.library, &object, look.scale, IMAGE_TIME_MS);
        let base = loaded.sheet;
        self.order.clear();
        self.order.extend_from_slice(visualization.sprites());
        self.order.sort_by(|a, b| a.layer.relative_depth.total_cmp(&b.layer.relative_depth));
        self.order.reverse();
        let (mut left, mut top, mut right, mut bottom) = (i32::MAX, i32::MAX, i32::MIN, i32::MIN);
        for s in &self.order {
            let l = &s.layer;
            (left, top) = (left.min(l.x), top.min(l.y));
            (right, bottom) = (right.max(l.x + l.frame.w as i32), bottom.max(l.y + l.frame.h as i32));
        }
        if self.order.is_empty() || right <= left || bottom <= top {
            return None;
        }
        for s in &self.order {
            let sheet = sheet(assets, &self.key, &mut self.palette_key, &mut self.used, base, s.palette)?;
            let l = &s.layer;
            let tex = sheet.sub(l.frame.x, l.frame.y, l.frame.w, l.frame.h)?;
            let quad = Quad::sprite(tex, (l.x - left) as f32, (l.y - top) as f32, l.frame.flip_h);
            out.push(if l.ink == Ink::Add { quad.blend(Blend::Add).tint(0xFFFFFF, l.alpha) } else { quad.tint(l.color, l.alpha) });
        }
        Some(ImageSize { w: right - left, h: bottom - top })
    }

    pub fn used(&self) -> &[String] {
        &self.used
    }
}

fn sheet(
    assets: &mut AssetStore,
    key: &str,
    palette_key: &mut String,
    used: &mut Vec<String>,
    base: Option<TexRect>,
    palette: Option<i32>,
) -> Option<TexRect> {
    match palette {
        None => base,
        Some(p) => {
            palette_key.clear();
            let _ = write!(palette_key, "{key}@{p}");
            if !used.iter().any(|k| k == palette_key.as_str()) {
                used.push(palette_key.clone());
            }
            assets.palette_sheet(palette_key, key, p)
        }
    }
}

pub struct LivePet {
    name: Box<str>,
    key: String,
    object: PetObject,
    visualization: PetVisualization,
    order: Vec<PetSprite>,
    palette_key: String,
    used: Vec<String>,
}

impl LivePet {
    pub fn new(gamedata: &Gamedata, figure: &str, direction: i32) -> Option<Self> {
        let name = gamedata.pets.name(pet_figure(figure).type_id)?;
        Some(Self {
            name: name.into(),
            key: format!("{KEY_PREFIX}{name}"),
            object: PetObject::new(figure, direction, false),
            visualization: PetVisualization::new(IMAGE_SEED),
            order: Vec::new(),
            palette_key: String::new(),
            used: Vec::new(),
        })
    }

    pub fn set_posture(&mut self, posture: &str) {
        self.object.set_posture(posture);
    }

    pub fn paint(&mut self, assets: &mut AssetStore, gamedata: &Gamedata, scale: i32, time_ms: f64, out: &mut Vec<Quad>) -> Option<()> {
        let loaded = assets.pet(&self.key, &self.name, gamedata)?;
        self.visualization.update(&self.name, &loaded.library, &self.object, scale, time_ms);
        let base = loaded.sheet;
        self.order.clear();
        self.order.extend_from_slice(self.visualization.sprites());
        self.order.sort_by(|a, b| b.layer.relative_depth.total_cmp(&a.layer.relative_depth));
        for sprite in &self.order {
            let sheet = sheet(assets, &self.key, &mut self.palette_key, &mut self.used, base, sprite.palette)?;
            let layer = &sprite.layer;
            let image = sheet.sub(layer.frame.x, layer.frame.y, layer.frame.w, layer.frame.h)?;
            let quad = Quad::sprite(image, layer.x as f32, layer.y as f32, layer.frame.flip_h);
            out.push(if layer.ink == Ink::Add { quad.blend(Blend::Add).tint(0xFFFFFF, layer.alpha) } else { quad.tint(layer.color, layer.alpha) });
        }
        self.used.clear();
        Some(())
    }
}

pub fn pet_figure(figure: &str) -> PetFigure {
    let d = PetFigureData::parse(&figure.replace("NaN", ""));
    PetFigure {
        type_id: d.type_id.unwrap_or(0),
        palette_id: d.palette_id.unwrap_or(0),
        color: format!("{:06X}", d.color.unwrap_or(room::pet::DEFAULT_COLOR)),
        breed_id: 0,
        custom_parts: d
            .custom_parts
            .iter()
            .map(|p| PetCustomPart { layer_id: p.layer_id, part_id: p.part_id, palette_id: p.palette_id })
            .collect(),
    }
}

pub fn place(quads: &mut [Quad], x: f32, y: f32, scale: f32) {
    for q in quads {
        q.origin = [x + q.origin[0] * scale, y + q.origin[1] * scale];
        q.axis_x = [q.axis_x[0] * scale, q.axis_x[1] * scale];
        q.axis_y = [q.axis_y[0] * scale, q.axis_y[1] * scale];
    }
}

#[cfg(test)]
mod tests {
    use proto::messages::PetCustomPart;

    use super::*;

    #[test]
    fn image_figures_match_the_room_engine_format() {
        let mut figure = PetFigure { type_id: 15, palette_id: 4, color: "00AAFF".into(), breed_id: 0, custom_parts: Vec::new() };
        let mut out = String::new();
        figure_string(&figure, true, &mut out);
        assert_eq!(out, "15 4 aaff 0");
        figure.custom_parts.push(PetCustomPart { layer_id: 1, part_id: 2, palette_id: 3 });
        figure_string(&figure, false, &mut out);
        assert_eq!(out, "15 4 aaff head 1 1 2 3");
    }
}
