mod drawing;

use ahash::AHashMap;
use glam::DVec3;
use quick_xml::events::{BytesStart, Event};

use crate::planes::PlaneKind;

pub use drawing::PlaneDrawing;

#[derive(Debug, Clone, Copy, PartialEq)]
struct NormalRange {
    min_x: f64,
    max_x: f64,
    min_y: f64,
    max_y: f64,
}

impl Default for NormalRange {
    fn default() -> Self {
        Self { min_x: -1.0, max_x: 1.0, min_y: -1.0, max_y: 1.0 }
    }
}

impl NormalRange {
    fn contains(&self, n: DVec3) -> bool {
        n.x >= self.min_x && n.x <= self.max_x && n.y >= self.min_y && n.y <= self.max_y
    }
}

#[derive(Debug, Clone)]
struct Bitmap {
    asset: std::sync::Arc<str>,
    range: NormalRange,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Repeat {
    Cells,
    Once,
    Random,
}

#[derive(Debug, Clone)]
struct Column {
    width: i32,
    repeat: Repeat,
    textures: Vec<Box<str>>,
}

#[derive(Debug, Clone)]
struct Matrix {
    range: NormalRange,
    repeat: Repeat,
    bottom_aligned: bool,
    columns: Vec<Column>,
}

impl Repeat {
    fn parse(mode: Option<&str>) -> Self {
        match mode {
            Some("random") => Self::Random,
            Some("none") => Self::Once,
            _ => Self::Cells,
        }
    }
}

#[derive(Debug, Clone)]
pub struct VisualLayer {
    material: Option<Box<str>>,
    pub color: u32,
    pub offset: i32,
}

#[derive(Debug, Default)]
struct Section {
    types: AHashMap<Box<str>, Vec<(u16, Vec<VisualLayer>)>>,
    materials: AHashMap<Box<str>, Vec<Matrix>>,
    textures: AHashMap<Box<str>, Vec<Bitmap>>,
}

#[derive(Debug, Default)]
pub struct RoomMaterials {
    floor: Section,
    wall: Section,
    landscape: Section,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PlaneLayer {
    pub asset: Option<std::sync::Arc<str>>,
    pub color: u32,
    pub offset: i32,
}

fn attr(e: &BytesStart, name: &str) -> Option<String> {
    e.try_get_attribute(name)
        .ok()
        .flatten()
        .and_then(|a| a.normalized_value(quick_xml::XmlVersion::Implicit1_0).ok())
        .map(|v| v.into_owned())
}

fn int(v: &str) -> Option<i64> {
    let v = v.trim();
    match v.strip_prefix("0x").or_else(|| v.strip_prefix("0X")) {
        Some(hex) => i64::from_str_radix(hex, 16).ok(),
        None => v.parse().ok(),
    }
}

fn range(e: &BytesStart) -> NormalRange {
    let f = |k: &str, d: f64| attr(e, k).and_then(|v| v.trim().parse().ok()).unwrap_or(d);
    NormalRange { min_x: f("normalMinX", -1.0), max_x: f("normalMaxX", 1.0), min_y: f("normalMinY", -1.0), max_y: f("normalMaxY", 1.0) }
}

impl RoomMaterials {
    pub fn parse(xml: &str) -> Result<Self, quick_xml::Error> {
        let mut reader = quick_xml::Reader::from_str(xml);
        reader.config_mut().trim_text(true);
        let mut out = Self::default();
        let mut section: Option<PlaneKind> = None;
        let mut current_type: Option<Box<str>> = None;
        let mut current_size: u16 = 0;
        let mut current_material: Option<Box<str>> = None;
        let mut current_texture: Option<Box<str>> = None;
        loop {
            let event = reader.read_event()?;
            let (e, closing) = match &event {
                Event::Start(e) => (Some(e.clone()), false),
                Event::Empty(e) => (Some(e.clone()), true),
                Event::End(e) => {
                    match e.name().as_ref() {
                        "floorData" | "wallData" | "landscapeData" => section = None,
                        "floor" | "wall" | "landscape" => current_type = None,
                        "material" => current_material = None,
                        "texture" => current_texture = None,
                        _ => {}
                    }
                    (None, true)
                }
                Event::Eof => break,
                _ => (None, true),
            };
            let Some(e) = e else { continue };
            let name = e.name();
            match name.as_ref() {
                "floorData" => section = Some(PlaneKind::Floor),
                "wallData" => section = Some(PlaneKind::Wall),
                "landscapeData" => section = Some(PlaneKind::Landscape),
                "floor" | "wall" | "landscape" if section.is_some() && !closing => current_type = attr(&e, "id").map(Into::into),
                "visualization" | "animatedVisualization" => current_size = attr(&e, "size").and_then(|s| s.parse().ok()).unwrap_or(0),
                "visualizationLayer" => {
                    let (Some(kind), Some(t)) = (section, current_type.clone()) else {
                        continue;
                    };
                    let layer = VisualLayer {
                        material: attr(&e, "materialId").map(Into::into),
                        color: attr(&e, "color").and_then(|c| int(&c)).unwrap_or(0xFFFFFF) as u32,
                        offset: attr(&e, "offset").and_then(|c| int(&c)).unwrap_or(0) as i32,
                    };
                    let sizes = out.section_mut(kind).types.entry(t).or_default();
                    match sizes.iter_mut().find(|(s, _)| *s == current_size) {
                        Some((_, layers)) => layers.push(layer),
                        None => sizes.push((current_size, vec![layer])),
                    }
                }
                "material" if !closing => current_material = attr(&e, "id").map(Into::into),
                "materialCellMatrix" => {
                    let (Some(kind), Some(m)) = (section, current_material.clone()) else {
                        continue;
                    };
                    out.section_mut(kind).materials.entry(m).or_default().push(Matrix {
                        range: range(&e),
                        repeat: Repeat::parse(attr(&e, "repeatMode").as_deref()),
                        bottom_aligned: attr(&e, "align").as_deref() == Some("bottom"),
                        columns: Vec::new(),
                    });
                }
                "materialCellColumn" => {
                    let (Some(kind), Some(m)) = (section, current_material.clone()) else {
                        continue;
                    };
                    if let Some(matrix) = out.section_mut(kind).materials.get_mut(&m).and_then(|v| v.last_mut()) {
                        matrix.columns.push(Column {
                            width: attr(&e, "width").and_then(|w| int(&w)).map_or(1, |w| w.max(1) as i32),
                            repeat: Repeat::parse(attr(&e, "repeatMode").as_deref()),
                            textures: Vec::new(),
                        });
                    }
                }
                "materialCell" => {
                    let (Some(kind), Some(m), Some(t)) = (section, current_material.clone(), attr(&e, "textureId")) else {
                        continue;
                    };
                    let matrix = out.section_mut(kind).materials.get_mut(&m).and_then(|v| v.last_mut());
                    if let Some(column) = matrix.and_then(|matrix| matrix.columns.last_mut()) {
                        column.textures.push(t.into());
                    }
                }
                "texture" if !closing => current_texture = attr(&e, "id").map(Into::into),
                "bitmap" => {
                    let (Some(kind), Some(t), Some(asset)) = (section, current_texture.clone(), attr(&e, "assetName")) else {
                        continue;
                    };
                    out.section_mut(kind).textures.entry(t).or_default().push(Bitmap { asset: asset.into(), range: range(&e) });
                }
                _ => {}
            }
        }
        Ok(out)
    }

    fn section_mut(&mut self, kind: PlaneKind) -> &mut Section {
        match kind {
            PlaneKind::Floor => &mut self.floor,
            PlaneKind::Wall => &mut self.wall,
            PlaneKind::Landscape => &mut self.landscape,
        }
    }

    fn section(&self, kind: PlaneKind) -> &Section {
        match kind {
            PlaneKind::Floor => &self.floor,
            PlaneKind::Wall => &self.wall,
            PlaneKind::Landscape => &self.landscape,
        }
    }

    pub fn layers(&self, kind: PlaneKind, type_id: &str, size: u16, normal: DVec3, out: &mut Vec<PlaneLayer>) {
        out.clear();
        let section = self.section(kind);
        out.extend(section.visual_layers(type_id, size).iter().map(|layer| {
            let asset = section
                .matrix(layer, normal)
                .and_then(|m| m.columns.iter().flat_map(|c| &c.textures).next())
                .and_then(|t| section.bitmap(t, normal))
                .cloned();
            PlaneLayer { asset, color: layer.color, offset: layer.offset }
        }));
    }
}

impl Section {
    fn visual_layers(&self, type_id: &str, size: u16) -> &[VisualLayer] {
        let sizes = self.types.get(type_id).or_else(|| self.types.get("default"));
        let nearest = sizes.and_then(|sizes| sizes.iter().min_by_key(|(s, _)| (*s as i32 - size as i32).abs()));
        nearest.map_or(&[], |(_, layers)| layers)
    }

    fn matrix(&self, layer: &VisualLayer, normal: DVec3) -> Option<&Matrix> {
        let matrices = self.materials.get(layer.material.as_deref()?)?;
        matrices.iter().find(|m| m.range.contains(normal)).or(matrices.first())
    }

    fn bitmap(&self, texture: &str, normal: DVec3) -> Option<&std::sync::Arc<str>> {
        let bitmaps = self.textures.get(texture)?;
        bitmaps.iter().find(|b| b.range.contains(normal)).or(bitmaps.first()).map(|b| &b.asset)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const XML: &str = r#"<visualizationData>
      <floorData><floors><floor id="111"><visualization size="64"><visualizationLayer color="0x999966" materialId="floor_64_1"/></visualization></floor></floors>
        <materials><material id="floor_64_1"><materialCellMatrix><materialCellColumn width="32"><materialCell textureId="floor_64_1"/></materialCellColumn></materialCellMatrix></material></materials>
        <textures><texture id="floor_64_1"><bitmap assetName="floor_texture_64_0_floor_basic"/></texture></textures></floorData>
      <wallData><walls><wall id="default"><visualization size="64"><visualizationLayer color="0xBCBFCE" materialId="w"/></visualization></wall></walls>
        <materials><material id="w"><materialCellMatrix><materialCellColumn width="32"><materialCell textureId="t"/></materialCellColumn></materialCellMatrix></material></materials>
        <textures><texture id="t"><bitmap assetName="left" normalMinX="0.0"/><bitmap assetName="right" normalMaxX="0.0"/></texture></textures></wallData>
    </visualizationData>"#;

    #[test]
    fn resolves_layers_by_type_size_and_normal() {
        let m = RoomMaterials::parse(XML).unwrap();
        let mut out = Vec::new();
        m.layers(PlaneKind::Floor, "111", 64, DVec3::new(0.0, 0.866, -0.5), &mut out);
        assert_eq!(out, vec![PlaneLayer { asset: Some("floor_texture_64_0_floor_basic".into()), color: 0x999966, offset: 0 }]);
        m.layers(PlaneKind::Wall, "999", 64, DVec3::new(0.707, -0.354, -0.612), &mut out);
        assert_eq!(out[0].asset.as_deref(), Some("left"));
        m.layers(PlaneKind::Wall, "999", 64, DVec3::new(-0.707, -0.354, -0.612), &mut out);
        assert_eq!(out[0].asset.as_deref(), Some("right"));
    }
}
