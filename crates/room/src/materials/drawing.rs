use std::sync::Arc;

use glam::DVec3;

use super::{Matrix, Repeat, RoomMaterials};
use crate::planes::PlaneKind;

const RANDOM_MODULUS: i32 = 16_777_216;
const RANDOM_MULTIPLIER: i64 = 69_069;
const RANDOM_INCREMENT: i64 = 5;
const COLUMN_SPREAD: i32 = 17_631;
const MAX_DISTINCT: usize = 1_000;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlaneDrawing {
    pub color: u32,
    pub bottom_aligned: bool,
    pub columns: Vec<Vec<Arc<str>>>,
}

pub(super) struct Randomizer(i32);

impl Randomizer {
    pub(super) fn new(seed: i32) -> Self {
        Self(seed)
    }

    fn below(&mut self, limit: i32) -> usize {
        let value = self.next();
        if limit < 1 { 0 } else { (f64::from(value) / f64::from(RANDOM_MODULUS) * f64::from(limit)) as usize }
    }

    pub(super) fn distinct(&mut self, count: usize, total: usize) -> Vec<usize> {
        if count > total || total > MAX_DISTINCT {
            return Vec::new();
        }
        let mut left: Vec<usize> = (0..=total).collect();
        (0..count).map(|_| left.remove(self.below(left.len() as i32 - 1))).collect()
    }

    fn next(&mut self) -> i32 {
        let value = (RANDOM_MULTIPLIER * i64::from(self.0) + RANDOM_INCREMENT) as i32;
        self.0 = value.wrapping_abs() % RANDOM_MODULUS;
        self.0
    }

    pub(super) fn column(&mut self, count: usize) -> usize {
        self.below(count as i32 * COLUMN_SPREAD).checked_rem(count).unwrap_or_default()
    }
}

impl Matrix {
    fn picked(&self, width: i32, seed: i32) -> Vec<&super::Column> {
        if self.repeat != Repeat::Random {
            return self.columns.iter().collect();
        }
        let mut random = Randomizer(seed);
        let (mut picked, mut covered) = (Vec::new(), 0);
        while covered < width {
            let Some(column) = self.columns.get(random.column(self.columns.len())) else { break };
            picked.push(column);
            if column.width <= 1 {
                break;
            }
            covered += column.width;
        }
        picked
    }
}

impl RoomMaterials {
    pub fn drawings(&self, kind: PlaneKind, type_id: &str, size: u16, normal: DVec3, (width, seed): (i32, i32)) -> Vec<PlaneDrawing> {
        let section = self.section(kind);
        let layers = section.visual_layers(type_id, size).iter();
        layers
            .filter_map(|layer| {
                if layer.material.is_none() {
                    return Some(PlaneDrawing { color: layer.color, bottom_aligned: false, columns: Vec::new() });
                }
                let matrix = section.matrix(layer.material.as_deref()?, normal)?;
                let columns: Vec<Vec<Arc<str>>> = matrix
                    .picked(width, seed)
                    .into_iter()
                    .filter_map(|column| {
                        let mut names: Vec<Arc<str>> = column.cells.iter().filter_map(|cell| section.bitmap(&cell.texture, normal)).cloned().collect();
                        if names.is_empty() {
                            return None;
                        }
                        if column.repeat == Repeat::Once {
                            names.push("".into());
                        }
                        Some(names)
                    })
                    .collect();
                (!columns.is_empty()).then_some(PlaneDrawing { color: layer.color, bottom_aligned: matrix.bottom_aligned, columns })
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const XML: &str = r#"<visualizationData><wallData>
      <walls><wall id="7"><visualization size="64"><visualizationLayer color="0x112233" materialId="m"/><visualizationLayer color="0x445566"/></visualization></wall></walls>
      <materials><material id="m"><materialCellMatrix repeatMode="random" align="bottom">
        <materialCellColumn width="32" repeatMode="none"><materialCell textureId="a"/></materialCellColumn>
        <materialCellColumn width="16"><materialCell textureId="b"/></materialCellColumn>
      </materialCellMatrix></material></materials>
      <textures><texture id="a"><bitmap assetName="wall_a"/></texture><texture id="b"><bitmap assetName="wall_b"/></texture></textures>
    </wallData></visualizationData>"#;

    #[test]
    fn random_columns_cover_the_plane_and_repeat_for_a_seed() {
        let materials = RoomMaterials::parse(XML).unwrap();
        let drawings = |seed| materials.drawings(PlaneKind::Wall, "7", 64, DVec3::X, (96, seed));
        let first = drawings(517);
        assert_eq!(first.len(), 2);
        assert_eq!((first[0].color, first[0].bottom_aligned), (0x11_22_33, true));
        let widths: i32 = first[0].columns.iter().map(|c| if &*c[0] == "wall_a" { 32 } else { 16 }).sum();
        assert!(widths >= 96, "columns {:?}", first[0].columns);
        assert!(first[0].columns.iter().all(|c| (c.len() == 2) == (&*c[0] == "wall_a")));
        assert_eq!(first, drawings(517));
        assert!(first[1].columns.is_empty() && first[1].color == 0x44_55_66);
    }

    #[test]
    fn the_randomizer_follows_the_reference_sequence() {
        let mut random = Randomizer(1);
        assert_eq!([random.next(), random.next(), random.next()], [69_074, 6_142_767, 4_241_496]);
    }
}
