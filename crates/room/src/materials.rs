mod assets;
mod drawing;
mod masks;
mod raster;

use ahash::AHashMap;
use glam::DVec3;
use quick_xml::events::{BytesStart, Event};

use crate::planes::PlaneKind;

pub use assets::{RoomAsset, RoomAssets};
pub use drawing::PlaneDrawing;
pub use masks::{DOOR, PlaneMasks};
pub use raster::{Area, MissingTexture, Piece, PlaneTexture, Texture};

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
    All,
    Once,
    Borders,
    Center,
    First,
    Last,
    Random,
}

#[derive(Debug, Clone, Default)]
struct Cell {
    texture: Box<str>,
    extras: Vec<std::sync::Arc<str>>,
    offsets: Vec<(i32, i32)>,
    limit: Option<usize>,
    extra_count: usize,
}

#[derive(Debug, Clone)]
struct Column {
    width: i32,
    repeat: Repeat,
    cells: Vec<Cell>,
}

#[derive(Debug, Clone)]
struct Matrix {
    range: NormalRange,
    repeat: Repeat,
    bottom_aligned: bool,
    columns: Vec<Column>,
}

impl Repeat {
    fn shared(mode: Option<&str>) -> Self {
        match mode {
            Some("borders") => Self::Borders,
            Some("center") => Self::Center,
            Some("first") => Self::First,
            Some("last") => Self::Last,
            _ => Self::All,
        }
    }

    fn of_matrix(mode: Option<&str>) -> Self {
        if mode == Some("random") { Self::Random } else { Self::shared(mode) }
    }

    fn of_column(mode: Option<&str>) -> Self {
        if mode == Some("none") { Self::Once } else { Self::shared(mode) }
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
    masks: PlaneMasks,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PlaneLayer {
    pub asset: Option<std::sync::Arc<str>>,
    pub color: u32,
    pub offset: i32,
}

impl Cell {
    fn add_extra(&mut self, e: &BytesStart) {
        let number = |key: &str| attr(e, key).and_then(|value| int(&value)).map(|value| value as i32);
        match e.name().as_ref() {
            "extraItemType" => self.extras.extend(attr(e, "assetName").map(std::sync::Arc::from)),
            "offset" => self.offsets.extend(number("x").zip(number("y"))),
            _ => self.limit = number("limitMax").map(|limit| limit.max(0) as usize),
        }
        self.extra_count = self.limit.unwrap_or(self.offsets.len());
    }
}

fn nearest_size<T>(sizes: &[(u16, T)], size: u16) -> Option<&T> {
    let mut nearest = 0;
    for index in 1..sizes.len() {
        let (before, here) = (i32::from(sizes[index - 1].0), i32::from(sizes[index].0));
        let size = i32::from(size);
        if here > size {
            if here - size < size - before {
                nearest = index;
            }
            break;
        }
        nearest = index;
    }
    sizes.get(nearest).map(|(_, value)| value)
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
        let mut current_mask: Option<String> = None;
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
                        "mask" => current_mask = None,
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
                        None => {
                            sizes.push((current_size, vec![layer]));
                            sizes.sort_by_key(|(size, _)| *size);
                        }
                    }
                }
                "material" if !closing => current_material = attr(&e, "id").map(Into::into),
                "materialCellMatrix" => {
                    let (Some(kind), Some(m)) = (section, current_material.clone()) else {
                        continue;
                    };
                    out.section_mut(kind).materials.entry(m).or_default().push(Matrix {
                        range: range(&e),
                        repeat: Repeat::of_matrix(attr(&e, "repeatMode").as_deref()),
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
                            repeat: Repeat::of_column(attr(&e, "repeatMode").as_deref()),
                            cells: Vec::new(),
                        });
                    }
                }
                "materialCell" => {
                    let (Some(kind), Some(m), Some(t)) = (section, current_material.clone(), attr(&e, "textureId")) else {
                        continue;
                    };
                    let matrix = out.section_mut(kind).materials.get_mut(&m).and_then(|v| v.last_mut());
                    if let Some(column) = matrix.and_then(|matrix| matrix.columns.last_mut()) {
                        column.cells.push(Cell { texture: t.into(), ..Cell::default() });
                    }
                }
                "extraItemData" | "extraItemType" | "offset" => {
                    let (Some(kind), Some(m)) = (section, current_material.as_deref()) else {
                        continue;
                    };
                    let matrix = out.section_mut(kind).materials.get_mut(m).and_then(|v| v.last_mut());
                    let cell = matrix.and_then(|matrix| matrix.columns.last_mut()).and_then(|column| column.cells.last_mut());
                    if let Some(cell) = cell {
                        cell.add_extra(&e);
                    }
                }
                "mask" => current_mask = attr(&e, "id"),
                "maskVisualization" => {
                    current_size = attr(&e, "size").and_then(|s| s.parse().ok()).unwrap_or(0);
                    if let Some(mask) = current_mask.as_deref() {
                        out.masks.add_size(mask, current_size);
                    }
                }
                "bitmap" if let Some(mask) = current_mask.as_deref() => {
                    if let Some(asset) = attr(&e, "assetName") {
                        out.masks.add_bitmap(mask, current_size, Bitmap { asset: asset.into(), range: range(&e) });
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

    pub fn masks(&self) -> &PlaneMasks {
        &self.masks
    }

    pub fn layers(&self, kind: PlaneKind, type_id: &str, size: u16, normal: DVec3, out: &mut Vec<PlaneLayer>) {
        out.clear();
        let section = self.section(kind);
        out.extend(section.visual_layers(type_id, size).iter().map(|layer| {
            let material = layer.material.as_deref();
            let asset = material
                .and_then(|material| section.matrix(material, normal))
                .and_then(|m| m.columns.iter().flat_map(|c| &c.cells).next())
                .and_then(|cell| section.bitmap(&cell.texture, normal))
                .cloned();
            PlaneLayer { asset, color: layer.color, offset: layer.offset }
        }));
    }
}

impl Section {
    fn visual_layers(&self, type_id: &str, size: u16) -> &[VisualLayer] {
        let sizes = self.types.get(type_id).or_else(|| self.types.get("default"));
        sizes.and_then(|sizes| nearest_size(sizes, size)).map_or(&[], Vec::as_slice)
    }

    fn matrix(&self, material: &str, normal: DVec3) -> Option<&Matrix> {
        self.materials.get(material)?.iter().find(|matrix| matrix.range.contains(normal))
    }

    fn bitmap(&self, texture: &str, normal: DVec3) -> Option<&std::sync::Arc<str>> {
        let bitmaps = self.textures.get(texture)?;
        bitmaps.iter().find(|bitmap| bitmap.range.contains(normal)).map(|bitmap| &bitmap.asset)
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
